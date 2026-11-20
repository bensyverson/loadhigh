//! The array rule `[for i in A..B: e]` as a value (03 ▸ Arrays; ldh-interp
//! array_rule.rs): B - A elements, `e` once for each `i` from A, in order.
//! The checker makes the bounds constants and, outside a top-level `let`,
//! `e` a fill that does not use `i` (D-ARRAY-RULE-NOT-FILL).
//!
//! A rule whose every element folds is numbers: the start image's (a
//! `var`'s, a field default's) or a `let`'s ROM data (composite.rs ▸
//! fold_leaves). One that does not is code where it runs. Assigned to a
//! top-level array of scalars, a `var` or a `let`'s cell at power-on
//! (power_on.rs) or a `var` in a script, it is a loop storing each element
//! at its index. A rule that uses its binder reaches there only as a
//! start (D-ARRAY-RULE-NOT-FILL), where nothing yet reads the array it
//! fills, so each element may be stored as it is computed. A fill (its
//! element uses no binder) computes its element once, before any store, and
//! the loop stores that value at every index: the interpreter computes the
//! whole rule before it assigns, so an element whose `fn` reads the array
//! must not see the stores already made. Anywhere else (a local, a field, an argument) a fill's element is
//! computed once and its leaves stand for every element: a fill's element
//! uses no binder, and what it may call is a `fn`, which writes nothing, so
//! once gives every element's value.

use ldh_ir::ast::{self, BinaryOp, ExprKind, Name, Operands, Origin, PlaceBase, StmtKind};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::{BinOp, Value};

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{array_of, fold_leaves_at};
use crate::fold::{Binders, fold_in};
use crate::refs::RefForm;

/// A rule's parts: binder, bounds and element.
type Rule<'e> = (ast::LocalSlot, &'e ast::Expr, &'e ast::Expr, &'e ast::Expr);

fn rule(e: &ast::Expr) -> Option<Rule<'_>> {
    match &e.kind {
        ExprKind::ArrayRule {
            binder,
            from,
            to,
            element,
        } => Some((*binder, from, to, element)),
        _ => None,
    }
}

/// Whether `e` reads the local in `slot`.
fn uses(e: &ast::Expr, slot: ast::LocalSlot) -> bool {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if matches!(e.kind, ExprKind::Name(Name::Local(s)) if s == slot) {
            return true;
        }
        stack.extend(ldh_ir::reach::expr_children(e));
    }
    false
}

/// Rule `e`'s bounds folded with `env`'s binders, where they span its
/// type's length: the first value and the length.
fn span(p: &ast::Program, e: &ast::Expr, env: &Binders) -> Option<(Value, u32)> {
    let (_, from, to, _) = rule(e)?;
    let ast::Type::Array(_, n) = &e.ty else {
        return None;
    };
    let (a, z) = (fold_in(p, from, env)?, fold_in(p, to, env)?);
    (a.ty() == z.ty() && z.raw() - a.raw() == i64::from(*n)).then_some((a, *n))
}

/// Rule `e`'s leaves where every element folds, inside the rules whose
/// binders `env` gives (composite.rs ▸ fold_leaves_at).
pub(crate) fn fold_rule(
    p: &ast::Program,
    e: &ast::Expr,
    refs: RefForm,
    depth: u8,
    env: &Binders,
) -> Option<Vec<Value>> {
    let (binder, _, _, element) = rule(e)?;
    let (a, n) = span(p, e, env)?;
    if !uses(element, binder) {
        let one = fold_leaves_at(p, element, refs, depth, env)?;
        return Some(
            one.iter()
                .cycle()
                .take(one.len() * n as usize)
                .copied()
                .collect(),
        );
    }
    let mut inner = env.to_vec();
    let mut out = Vec::new();
    for i in a.raw()..a.raw() + i64::from(n) {
        inner.push((binder.0, Value::new(i, a.ty())));
        out.extend(fold_leaves_at(p, element, refs, depth, &inner)?);
        inner.pop();
    }
    Some(out)
}

impl Lower<'_> {
    /// Rule `e`'s leaves: its numbers where it folds, else a fill's
    /// element's leaves for each element, each element past the first
    /// copied into temporaries of its own, so a local's elements are
    /// distinct places.
    pub(crate) fn rule_parts(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let p = self.m.p;
        if let Some(v) = crate::composite::fold_leaves_in(p, e, self.m.refs) {
            return Ok(v
                .into_iter()
                .map(|v| Operand::Imm {
                    value: v.raw(),
                    ty: v.ty(),
                })
                .collect());
        }
        let (binder, _, _, element) = rule(e).ok_or_else(|| self.not_rule(o))?;
        let (_, n) = span(p, e, &[]).ok_or_else(|| self.unspanned(o))?;
        if uses(element, binder) {
            return Err(self.unsupported(
                "an array rule over its name that does not fold, other than a top-level array's start",
                o,
            ));
        }
        let one = self.parts(element)?;
        let mut out = one.clone();
        for _ in 1..n {
            for s in &one {
                if matches!(s, Operand::Imm { .. }) {
                    out.push(s.clone());
                    continue;
                }
                let t = self.temp_of(s.ty(), o)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: t.clone(),
                        src: s.clone(),
                    },
                );
                out.push(t);
            }
        }
        Ok(out)
    }

    /// `place = e`, `e` a rule, where `place` is a whole top-level array
    /// of scalars: a loop storing each element at its
    /// index (`for i in A..B { place[i - A] = e }`). False where the rule
    /// is another's: its leaves (rule_parts).
    pub(crate) fn assign_rule(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        e: &ast::Expr,
    ) -> Result<bool, LowerError> {
        let Some((binder, from, to, element)) = rule(e) else {
            return Ok(false);
        };
        let global = matches!(place.base, PlaceBase::Name(Name::Global(_)));
        if !global || !place.segs.is_empty() || array_of(&place.ty).is_none() {
            return Ok(false);
        }
        let (a, n) = span(self.m.p, e, &[]).ok_or_else(|| self.unspanned(o))?;
        if !uses(element, binder) {
            return self.assign_fill(o, place, element, n).map(|()| true);
        }
        let i = ast::Expr {
            ty: from.ty.clone(),
            origin: from.origin,
            kind: ExprKind::Name(Name::Local(binder)),
        };
        let index = if a.raw() == 0 {
            i
        } else {
            ast::Expr {
                ty: from.ty.clone(),
                origin: from.origin,
                kind: ExprKind::Binary {
                    op: BinaryOp::Arith(BinOp::Sub),
                    operands: Operands::Scalar(a.ty()),
                    lhs: Box::new(i),
                    rhs: Box::new(from.clone()),
                },
            }
        };
        let mut at = place.clone();
        let ast::Type::Array(elem, _) = &place.ty else {
            return Err(self.not_rule(o));
        };
        at.ty = (**elem).clone();
        at.segs.push(ast::PlaceSeg::Index {
            base_ty: place.ty.clone(),
            index: Box::new(index),
        });
        let body = vec![ast::Stmt {
            origin: *o,
            kind: StmtKind::Assign {
                place: at,
                value: element.clone(),
            },
        }];
        let source = ast::ForSource::Range {
            binder: ast::Binder {
                slot: binder,
                origin: from.origin,
            },
            from: from.clone(),
            to: to.clone(),
            inclusive: false,
        };
        self.for_stmt(o, &source, &body)?;
        Ok(true)
    }

    /// `place = [for i in A..B: element]` for a fill: the element computed
    /// once, then stored at each of the `n` indexes by a byte counter that
    /// wraps to 0 after index 255, so 256 elements are one loop.
    fn assign_fill(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        element: &ast::Expr,
        n: u32,
    ) -> Result<(), LowerError> {
        if n > 256 {
            return Err(self.unsupported(
                "an array of more than 256 elements (an index is one byte)",
                o,
            ));
        }
        let PlaceBase::Name(Name::Global(g)) = place.base else {
            return Err(self.not_rule(o));
        };
        let array = self
            .statics
            .vars
            .get(&g.0)
            .map(|s| s.offset)
            .ok_or_else(|| self.unsupported("an index into this array", o))?;
        if n == 0 {
            return Ok(());
        }
        let mark = self.next_temp;
        let mut src = self.expr(element)?;
        if !matches!(src, Operand::Imm { .. } | Operand::Tmp { .. }) {
            let t = self.temp_of(src.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src,
                },
            );
            src = t;
        }
        let u8_ = ldh_tables::Scalar::U8;
        let index = self.temp_of(u8_, o)?;
        self.op(
            o,
            Op::Copy {
                dst: index.clone(),
                src: Operand::Imm { value: 0, ty: u8_ },
            },
        );
        let (body, exit) = (self.new_block(o), self.new_block(o));
        self.finish(o, Term::Goto(body));
        self.enter(body);
        self.op(
            o,
            Op::StoreAt {
                array,
                index: index.clone(),
                src,
            },
        );
        self.op(
            o,
            Op::Bin {
                op: Arith::Add,
                dst: index.clone(),
                a: index.clone(),
                b: Operand::Imm { value: 1, ty: u8_ },
            },
        );
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Ne,
                    a: index,
                    b: Operand::Imm {
                        value: i64::from(n % 256),
                        ty: u8_,
                    },
                },
                then: body,
                otherwise: exit,
            },
        );
        self.enter(exit);
        self.next_temp = mark;
        Ok(())
    }

    fn not_rule(&self, o: &Origin) -> LowerError {
        LowerError::Internal(format!("an array rule of no rule at {}", self.m.at(o)))
    }

    /// The checker counts a rule's length only from literal bounds (03 ▸
    /// Arrays); other constants that disagree with its type are refused.
    fn unspanned(&self, o: &Origin) -> LowerError {
        self.unsupported("an array rule whose bounds do not fold to its length", o)
    }
}
