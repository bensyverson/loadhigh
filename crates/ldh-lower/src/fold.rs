//! Start values folded to constants: a `var`'s, a field's default. The
//! ROM's start image holds numbers, so a value the lowering cannot fold is
//! refused by name, never started at 0 (review rv112 F6). The arithmetic
//! is ldh-tables' one-type rows, the interpreter's own, so a folded value
//! is the value the interpreter starts with.

use ldh_ir::ast::{
    self, Arg, BinaryOp, Builtin, Callee, Cast, Check, Conversion, ExprKind, Name, Operands,
    UnaryOp,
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

/// The key a `fn`'s parameter has among the binders while its body is
/// folded (fold_fn.rs): the parameter's index with this bit set, apart
/// from any local's slot.
pub(crate) const PARAM: u32 = 1 << 31;

/// How many expressions one top-level fold may visit before it gives up
/// (None, so the `let` stays code): `DEPTH` bounds depth, not breadth, and
/// a `fn` calling the next one several times over is exponential. A table
/// entry costs tens of steps.
const STEPS: u32 = 100_000;

thread_local! {
    static LEFT: std::cell::Cell<u32> = const { std::cell::Cell::new(STEPS) };
}

/// `e`'s value, or None where it is not a constant this folds: a number,
/// a top-level `let`, and arithmetic, conversions and negation of those.
pub(crate) fn fold(p: &ast::Program, e: &ast::Expr) -> Option<Value> {
    LEFT.set(STEPS);
    fold_at(p, e, DEPTH, &[])
}

/// [`fold`] inside array rules whose binders have the values `env` gives.
pub(crate) fn fold_in(p: &ast::Program, e: &ast::Expr, env: &Binders) -> Option<Value> {
    LEFT.set(STEPS);
    fold_at(p, e, DEPTH, env)
}

pub(crate) fn fold_at(p: &ast::Program, e: &ast::Expr, depth: u8, env: &Binders) -> Option<Value> {
    let depth = depth.checked_sub(1)?;
    LEFT.set(LEFT.get().checked_sub(1)?);
    let sub = |x: &ast::Expr| fold_at(p, x, depth, env);
    match &e.kind {
        ExprKind::Const(v) => Some(*v),
        // A rule's binder has the smallest type holding its range
        // (`0..256` makes a `u8`), and its bounds' (a `u16`) are what it
        // is stepped in: it is read at its own type.
        ExprKind::Name(Name::Local(s)) => env
            .iter()
            .rev()
            .find(|(slot, _)| *slot == s.0)
            .map(|&(_, v)| Value::new(v.raw(), scalar(&e.ty).unwrap_or(v.ty()))),
        ExprKind::Name(Name::Param(i)) => env
            .iter()
            .rev()
            .find(|(slot, _)| *slot == (PARAM | i.0))
            .map(|&(_, v)| v),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            if sub(cond)?.raw() != 0 {
                sub(then)
            } else {
                sub(otherwise)
            }
        }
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
                // The interpreter's checked casts into a row, an index or a
                // frame stop a run past the rows; the ROM makes no debug
                // checks.
                Conversion::Cast {
                    cast: Cast::TagInt | Cast::IntIndex | Cast::IntRow | Cast::IntFrame,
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
            if let Callee::Fn(id) = c.callee {
                let mut args = Vec::new();
                for a in &c.args {
                    let Arg::Value(x) = a else { return None };
                    args.push(sub(x)?);
                }
                return crate::fold_fn::call(p, id, args, depth);
            }
            let Callee::Builtin(b) = c.callee else {
                return None;
            };
            if let (Builtin::Min | Builtin::Max, [first, rest @ ..]) = (b, c.args.as_slice()) {
                let f = if b == Builtin::Max {
                    one_type::max
                } else {
                    one_type::min
                };
                let Arg::Value(first) = first else {
                    return None;
                };
                let mut acc = sub(first)?;
                for a in rest {
                    let Arg::Value(x) = a else { return None };
                    acc = f(acc, sub(x)?).ok()?;
                }
                return Some(acc);
            }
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
                // `abs` of a signed minimum overflows, a fault the
                // interpreter reports; it does not fold.
                Builtin::Abs => {
                    let v = sub(arg)?;
                    (!(v.ty().signed() && v.raw() == v.ty().lo()))
                        .then(|| Value::new(v.raw().abs(), v.ty()))
                }
                Builtin::Sign => Some(Value::new(sub(arg)?.raw().signum(), scalar(&e.ty)?)),
                _ => None,
            }
        }
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => one_type::neg(sub(operand)?).ok(),
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => Some(Value::bool(sub(operand)?.raw() == 0)),
        ExprKind::Binary {
            op: op @ (BinaryOp::And | BinaryOp::Or),
            lhs,
            rhs,
            ..
        } => {
            // Short-circuit, as the interpreter does.
            let l = sub(lhs)?;
            if (l.raw() != 0) == (*op == BinaryOp::Or) {
                Some(Value::bool(l.raw() != 0))
            } else {
                Some(Value::bool(sub(rhs)?.raw() != 0))
            }
        }
        ExprKind::Binary {
            op,
            operands,
            lhs,
            rhs,
        } => {
            let (a, b) = (sub(lhs)?, sub(rhs)?);
            match (op, operands) {
                (BinaryOp::Arith(o), Operands::Scalar(_)) => one_type::binop(*o, a, b).ok(),
                // A compare of two types is the lowering's to widen.
                (BinaryOp::Arith(o), Operands::Compare { .. }) if a.ty() == b.ty() => {
                    one_type::binop(*o, a, b).ok()
                }
                (BinaryOp::Wrap(w), Operands::Scalar(_)) => {
                    let w = match w {
                        ast::WrapOp::Add => WrapOp::Add,
                        ast::WrapOp::Sub => WrapOp::Sub,
                        ast::WrapOp::Mul => WrapOp::Mul,
                    };
                    one_type::wrapping(w, a, b).ok()
                }
                (BinaryOp::Sat(s @ (SatOp::Add | SatOp::Sub)), Operands::Scalar(_)) => {
                    one_type::saturating(*s, a, b).ok()
                }
                (BinaryOp::Shl | BinaryOp::Shr, Operands::Shift { .. }) => {
                    let n = u32::try_from(b.raw()).ok()?;
                    Some(if *op == BinaryOp::Shl {
                        ldh_tables::shl(a, n)
                    } else {
                        ldh_tables::shr(a, n)
                    })
                }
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
