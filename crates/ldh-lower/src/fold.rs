//! Start values folded to constants: a `var`'s, a field's default. The
//! ROM's start image holds numbers, so a value the lowering cannot fold is
//! refused by name, never started at 0 (review rv112 F6). The arithmetic
//! is ldh-tables' one-type rows, the interpreter's own, so a folded value
//! is the value the interpreter starts with.

use ldh_ir::ast::{
    self, Arg, BinaryOp, Builtin, Callee, Cast, Check, Conversion, ExprKind, Name, UnaryOp,
};
use ldh_tables::one_type::{self, WrapOp};
use ldh_tables::{SatOp, Scalar, Value, checked_as, convert};

/// How many top-level `let`s a start value may name through one another;
/// the checker refuses a cycle, so this only bounds the recursion.
const DEPTH: u8 = 32;

/// The array rule binders in scope where a value is folded, innermost
/// last: each binder's slot and its value for the element being folded
/// (array_rules.rs).
pub(crate) type Binders = [(u32, Value)];

/// `e`'s value, or None where it is not a constant this folds: a number,
/// a top-level `let`, and arithmetic, conversions and negation of those.
pub(crate) fn fold(p: &ast::Program, e: &ast::Expr) -> Option<Value> {
    fold_at(p, e, DEPTH, &[])
}

/// [`fold`] inside array rules whose binders have the values `env` gives.
pub(crate) fn fold_in(p: &ast::Program, e: &ast::Expr, env: &Binders) -> Option<Value> {
    fold_at(p, e, DEPTH, env)
}

fn fold_at(p: &ast::Program, e: &ast::Expr, depth: u8, env: &Binders) -> Option<Value> {
    let depth = depth.checked_sub(1)?;
    let sub = |x: &ast::Expr| fold_at(p, x, depth, env);
    match &e.kind {
        ExprKind::Const(v) => Some(*v),
        ExprKind::Name(Name::Local(s)) => env
            .iter()
            .rev()
            .find(|(slot, _)| *slot == s.0)
            .map(|&(_, v)| v),
        ExprKind::Member(m) if matches!(e.ty, ast::Type::Enum(_) | ast::Type::Dir) => {
            Some(Value::new(i64::from(m.0), Scalar::U8))
        }
        // A row by name is its index (03 ▸ Tables).
        ExprKind::Row(_, r) => Some(Value::new(i64::from(r.0), scalar(&e.ty)?)),
        ExprKind::TileKind { kind, .. } | ExprKind::Frame { frame: kind, .. } => {
            Some(Value::new(i64::from(*kind), Scalar::U8))
        }
        ExprKind::Anim { sprite, anim } => {
            crate::anims::code(p, *sprite, *anim).map(|c| Value::new(i64::from(c), Scalar::U8))
        }
        ExprKind::Name(Name::Asset(a)) => match p.assets.get(a.index())?.kind {
            ast::AssetKind::Picture => {
                crate::blits::picture_index(p, *a).map(|i| Value::new(i as i64, Scalar::U8))
            }
            _ => crate::maps::handle(p, *a).map(|h| Value::new(h as i64, Scalar::U8)),
        },
        ExprKind::Name(Name::Global(g)) => {
            let d = &p.globals[g.index()];
            if d.mutability == ast::Mutability::Var {
                return None;
            }
            // A `let`'s definition sees no binder of the rule that names it.
            fold_at(p, d.value.as_ref()?, depth, &[])
        }
        ExprKind::Convert { conversion, value } => {
            let to = scalar(&e.ty)?;
            let v = sub(value)?;
            match conversion {
                Conversion::Widen | Conversion::IndexInt => Some(convert(v, to)),
                // The interpreter's checked casts into a row or an index
                // stop a run past the rows; the ROM makes no debug checks.
                Conversion::Cast {
                    cast: Cast::TagInt | Cast::IntIndex | Cast::IntRow,
                    ..
                } => Some(convert(v, to)),
                Conversion::Cast {
                    cast: Cast::Number | Cast::BoolInt | Cast::BoolFixed,
                    check,
                } => match check {
                    Check::Checked => checked_as(v, to).ok(),
                    Check::Unchecked => Some(convert(v, to)),
                },
                _ => None,
            }
        }
        ExprKind::Call(c) => {
            let Callee::Builtin(b) = c.callee else {
                return None;
            };
            let [Arg::Value(arg)] = c.args.as_slice() else {
                return None;
            };
            match b {
                // The one `SIN` table both executors read (ldh-interp
                // builtins.rs): `cos` is the entry a quarter turn on, the
                // byte angle wrapping.
                Builtin::Sin | Builtin::Cos => {
                    let index = sub(arg)?.raw() as u8;
                    let index = if b == Builtin::Cos {
                        index.wrapping_add(64)
                    } else {
                        index
                    };
                    Some(ldh_tables::SIN.at(index))
                }
                // The fraction cleared, as the interpreter's three do.
                Builtin::Floor => Some(ldh_tables::floor(sub(arg)?)),
                Builtin::Ceil => Some(ldh_tables::ceil(sub(arg)?)),
                Builtin::Round => Some(ldh_tables::round(sub(arg)?)),
                _ => None,
            }
        }
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => one_type::neg(sub(operand)?).ok(),
        ExprKind::Binary { op, lhs, rhs, .. } => {
            let (a, b) = (sub(lhs)?, sub(rhs)?);
            match op {
                BinaryOp::Arith(o) => one_type::binop(*o, a, b).ok(),
                BinaryOp::Wrap(w) => {
                    let w = match w {
                        ast::WrapOp::Add => WrapOp::Add,
                        ast::WrapOp::Sub => WrapOp::Sub,
                        ast::WrapOp::Mul => WrapOp::Mul,
                    };
                    one_type::wrapping(w, a, b).ok()
                }
                BinaryOp::Sat(s @ (SatOp::Add | SatOp::Sub)) => one_type::saturating(*s, a, b).ok(),
                _ => None,
            }
        }
        _ => None,
    }
    .filter(|v| scalar(&e.ty) == Some(v.ty()))
}

/// A start value's storage: an enum (or `Dir`) is its tag, a `u8`.
fn scalar(t: &ast::Type) -> Option<Scalar> {
    match t {
        ast::Type::Scalar(s) => Some(*s),
        ast::Type::Enum(_)
        | ast::Type::Dir
        | ast::Type::Tile(_)
        | ast::Type::Frame(_)
        | ast::Type::Anim(_)
        | ast::Type::Map(_)
        | ast::Type::Asset(ast::AssetKind::Map | ast::AssetKind::Picture) => Some(Scalar::U8),
        ast::Type::Index(_, w) | ast::Type::Row(_, w) => Some(w.scalar()),
        _ => None,
    }
}
