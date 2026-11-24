//! `any(arr, pred)` and `all(arr, pred)` over an array (03 ▸ A protocol as
//! the set of its live conformers, Revision 115; ldh-interp builtins.rs ▸
//! any_all): `pred` with `it` each element in index order, left on the
//! first element that settles the answer, every element visited (an
//! array's walk skips nothing, a reference to a killed actor included).
//!
//! `it` is the element at a hidden byte counter, `arr[c]`, put in the
//! predicate's place before it is lowered, so a field, a nested record or
//! a reference read through `it` is the computed-index read it would be
//! written out (indexed.rs). The interpreter tests a copy of the array
//! taken as the call begins; this reads it in place, which sees the same
//! values, since what a predicate may call is a `fn`, which writes nothing
//! (D-FN-IMPURE), and an expression cannot wait. A set the computed-index
//! read refuses (a script's local array) is refused there, by name.

use ldh_ir::ast::{self, Arg, Builtin, Callee, Expr, ExprKind, Hidden, Name, Origin, PlaceBase};
use ldh_ir::ast::{PlaceSeg, TemplatePart};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The local slot standing for the counter in `arr[c]`, which no local has
/// (protocols.rs's `it` is `u32::MAX`, pool_values.rs's item `u32::MAX - 1`).
pub(crate) const COUNTER: u32 = u32::MAX - 2;

/// The operand of [`COUNTER`]: the walk's byte while its predicate is
/// lowered, None elsewhere.
pub(crate) type Counter = Option<Operand>;

impl Lower<'_> {
    /// `dst` = `any(set, pred)` (`any` true) or `all(set, pred)`, `set` an
    /// array.
    pub(crate) fn any_all_array(
        &mut self,
        any: bool,
        set: &Expr,
        pred: &Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let ast::Type::Array(elem, n) = &set.ty else {
            return Err(LowerError::Internal(format!(
                "{}: an array walk of no array",
                self.m.at(o)
            )));
        };
        if *n > 256 {
            return Err(self.unsupported("an `any` or `all` over more than 256 elements", o));
        }
        let imm = |value: i64, ty: Scalar| Operand::Imm { value, ty };
        // The answer is kept apart until the walk ends: `dst` may be a
        // place the predicate reads, which the interpreter assigns after.
        let ty = dst.ty();
        let acc = self.temp_of(ty, o)?;
        self.op(
            o,
            Op::Copy {
                dst: acc.clone(),
                src: imm(i64::from(!any), ty),
            },
        );
        if *n > 0 {
            let counter = self.temp_of(Scalar::U8, o)?;
            self.op(
                o,
                Op::Copy {
                    dst: counter.clone(),
                    src: imm(0, Scalar::U8),
                },
            );
            let hidden = Origin::hidden(o.file, o.span, Hidden::Temporary);
            let element = Expr {
                ty: (**elem).clone(),
                origin: hidden,
                kind: ExprKind::Index {
                    base: Box::new(set.clone()),
                    index: Box::new(Expr {
                        ty: ast::Type::Scalar(Scalar::U8),
                        origin: hidden,
                        kind: ExprKind::Name(Name::Local(ast::LocalSlot(COUNTER))),
                    }),
                },
            };
            let mut pred = pred.clone();
            put_it(&mut pred, &element);
            let (body, out) = (self.new_block(o), self.new_block(o));
            self.finish(o, Term::Goto(body));
            self.enter(body);
            let (yes, no) = (self.new_block(o), self.new_block(o));
            let outer = self.counter.replace(counter.clone());
            let lowered = self.branch(&pred, yes, no);
            self.counter = outer;
            lowered?;
            let (settles, next) = if any { (yes, no) } else { (no, yes) };
            self.enter(settles);
            self.op(
                o,
                Op::Copy {
                    dst: acc.clone(),
                    src: imm(i64::from(any), ty),
                },
            );
            self.finish(o, Term::Goto(out));
            self.enter(next);
            self.op(
                o,
                Op::Bin {
                    op: Arith::Add,
                    dst: counter.clone(),
                    a: counter.clone(),
                    b: imm(1, Scalar::U8),
                },
            );
            // 256 elements end where the byte wraps to 0.
            self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Ne,
                        a: counter,
                        b: imm(i64::from(*n % 256), Scalar::U8),
                    },
                    then: body,
                    otherwise: out,
                },
            );
            self.enter(out);
        }
        self.op(o, Op::Copy { dst, src: acc });
        Ok(())
    }
}

/// `e` with each `it` of its own replaced by `element`: a nested `any`'s or
/// `all`'s predicate binds its own (and the checker refuses an `it` there,
/// D-AMBIGUOUS-NAME), so only its set is entered.
fn put_it(e: &mut Expr, element: &Expr) {
    if matches!(e.kind, ExprKind::Name(Name::Builtin(ast::BuiltinValue::It))) {
        *e = element.clone();
        return;
    }
    let nested = matches!(&e.kind, ExprKind::Call(c)
        if matches!(c.callee, Callee::Builtin(Builtin::Any | Builtin::All)));
    for (i, x) in children_mut(e).into_iter().enumerate() {
        if !nested || i == 0 {
            put_it(x, element);
        }
    }
}

/// [`ldh_ir::reach::expr_children`], mutably, each kind named so that a
/// new one fails to compile here. A predicate holds no `await` (a whole
/// right-hand side, whose operands a predicate has no place for), so that
/// is not entered.
fn children_mut(e: &mut Expr) -> Vec<&mut Expr> {
    match &mut e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => {
            let mut out = Vec::new();
            for a in &mut c.args {
                match a {
                    Arg::Value(x) => out.push(x),
                    Arg::Inout(p) => {
                        if let PlaceBase::ActorField { actor, .. } = &mut p.base {
                            out.push(&mut **actor);
                        }
                        for seg in &mut p.segs {
                            if let PlaceSeg::Index { index, .. } = seg {
                                out.push(&mut **index);
                            }
                        }
                    }
                }
            }
            out
        }
        ExprKind::Template(parts) => parts
            .iter_mut()
            .filter_map(|p| match p {
                TemplatePart::Hole { value, .. } => Some(value),
                TemplatePart::Text(_) => None,
            })
            .collect(),
        ExprKind::Field { base, .. }
        | ExprKind::OptField { base, .. }
        | ExprKind::Alive(base)
        | ExprKind::OptAlive(base)
        | ExprKind::Unary { operand: base, .. }
        | ExprKind::Convert { value: base, .. }
        | ExprKind::Is { value: base, .. } => vec![&mut **base],
        ExprKind::Index { base: a, index: b }
        | ExprKind::Coalesce {
            value: a,
            default: b,
        }
        | ExprKind::Binary { lhs: a, rhs: b, .. }
        | ExprKind::Vector { x: a, y: b } => vec![&mut **a, &mut **b],
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => vec![&mut **cond, &mut **then, &mut **otherwise],
        ExprKind::Record { fields: xs, .. }
        | ExprKind::Variant { payload: xs, .. }
        | ExprKind::Array(xs) => xs.iter_mut().collect(),
        ExprKind::ArrayRule {
            from, to, element, ..
        } => vec![&mut **from, &mut **to, &mut **element],
        ExprKind::Spawn(sp) => sp.args.iter_mut().map(|a| &mut a.value).collect(),
        ExprKind::Error
        | ExprKind::Const(_)
        | ExprKind::Text(_)
        | ExprKind::None
        | ExprKind::Name(_)
        | ExprKind::Member(_)
        | ExprKind::Row(..)
        | ExprKind::Frame { .. }
        | ExprKind::Frames(_)
        | ExprKind::Anim { .. }
        | ExprKind::TileKind { .. }
        | ExprKind::Button { .. }
        | ExprKind::SceneMap(_)
        | ExprKind::Await(_)
        | ExprKind::Default(_) => Vec::new(),
    }
}
