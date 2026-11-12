//! The arithmetic of values over ldh-tables' primitives (04 ▸ 6): literals
//! taking their context's type, folding, shifts and saturation.

use ldh_syntax::ast;
use ldh_tables::{BinOp, SatOp, Scalar, Value, shl, shr};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::value::{Val, to_scalar};

/// The value of an integer literal's text: decimal, `0x` or `0b`, with `_`.
pub fn int_literal(text: &str) -> Option<i64> {
    let t = text.replace('_', "");
    if let Some(h) = t.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = t.strip_prefix("0b") {
        i64::from_str_radix(b, 2).ok()
    } else {
        t.parse().ok()
    }
}

/// The name a pattern binds, when it is a plain name.
pub fn binder<'a>(p: &ast::Pattern<'a>) -> Option<&'a str> {
    match p.shape() {
        ast::PatternShape::Path { path, subs: None } if path.len() == 1 => Some(path[0].text),
        _ => None,
    }
}

/// The ldh-tables operator for a syntax operator that converts both
/// operands to a common type. A wrap, `+%`, is its plain operator: the root
/// rows' `+` already wraps in the common type ldh-check gives it, which is
/// the type it checks the wrap in until the hard line (rulings ▸
/// Fifty-second round 1; leaf cl5jx3 moves both to `one_type::wrapping`).
pub fn table_op(op: ast::BinOp) -> Option<BinOp> {
    use ast::BinOp as S;
    Some(match op {
        S::Add | S::WrapAdd => BinOp::Add,
        S::Sub | S::WrapSub => BinOp::Sub,
        S::Mul | S::WrapMul => BinOp::Mul,
        S::Div => BinOp::Div,
        S::Rem => BinOp::Rem,
        S::Lt => BinOp::Lt,
        S::Le => BinOp::Le,
        S::Gt => BinOp::Gt,
        S::Ge => BinOp::Ge,
        S::Eq => BinOp::Eq,
        S::Ne => BinOp::Ne,
        S::BitAnd => BinOp::BitAnd,
        S::BitOr => BinOp::BitOr,
        S::BitXor => BinOp::BitXor,
        _ => return None,
    })
}

/// `l op r` for any syntax operator but `&&`, `||` and the ranges, by 04
/// ▸ 6: what a binary expression and a compound assignment on an untyped
/// local both compute.
pub fn operate<'a>(op: ast::BinOp, l: &Val<'a>, r: &Val<'a>, at: &str) -> R<Val<'a>> {
    use ast::BinOp as S;
    match op {
        S::Shl | S::Shr => shift(op == S::Shl, l, r, at),
        S::SatAdd => saturate(SatOp::Add, l, r, at),
        S::SatSub => saturate(SatOp::Sub, l, r, at),
        _ => match table_op(op) {
            Some(t) => arith(t, l, r, at),
            None => Err(Unsupported::new("a range outside a `for`", at).into()),
        },
    }
}

/// Two literals folded to their exact value (04 ▸ 6: on literals alone an
/// operation is exact); one past 64 bits is a limit, not a wrap.
fn fold(op: BinOp, a: i64, b: i64, at: &str) -> R<Val<'static>> {
    let cmp = |c: bool| Ok(Val::Num(Value::bool(c)));
    let exact = |r: Option<i64>| r.ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at));
    Ok(Val::IntLit(match op {
        BinOp::Add => exact(a.checked_add(b))?,
        BinOp::Sub => exact(a.checked_sub(b))?,
        BinOp::Mul => exact(a.checked_mul(b))?,
        BinOp::Div | BinOp::Rem if b == 0 => return Err(DebugCheck::DivisionByZero.into()),
        BinOp::Div => exact(a.checked_div(b))?,
        // `i64::MIN % -1` is exactly 0, which `checked_rem` cannot give.
        BinOp::Rem if b == -1 => 0,
        BinOp::Rem => exact(a.checked_rem(b))?,
        BinOp::BitAnd => a & b,
        BinOp::BitOr => a | b,
        BinOp::BitXor => a ^ b,
        BinOp::Lt => return cmp(a < b),
        BinOp::Le => return cmp(a <= b),
        BinOp::Gt => return cmp(a > b),
        BinOp::Ge => return cmp(a >= b),
        BinOp::Eq => return cmp(a == b),
        BinOp::Ne => return cmp(a != b),
    }))
}

/// Two numbers as values of one operation: a literal takes the other
/// operand's type, and a fixed-point literal is `px` beside a `px` and `fx`
/// otherwise (04 ▸ 6).
pub fn typed_pair(a: &Val<'_>, b: &Val<'_>, at: &str) -> R<(Value, Value)> {
    let fixed_ty = |other: &Val<'_>| match other {
        Val::Num(n) if n.ty() == Scalar::Px => Scalar::Px,
        _ => Scalar::Fx,
    };
    Ok(match (a, b) {
        (Val::Num(x), Val::Num(y)) => (*x, *y),
        (Val::Num(x), Val::IntLit(_)) => (*x, to_scalar(b, x.ty(), at)?),
        (Val::IntLit(_), Val::Num(y)) => (to_scalar(a, y.ty(), at)?, *y),
        (Val::FixedLit(_), _) => {
            let t = fixed_ty(b);
            let y = match b {
                Val::Num(y) => *y,
                _ => to_scalar(b, t, at)?,
            };
            (to_scalar(a, t, at)?, y)
        }
        (_, Val::FixedLit(_)) => {
            let (y, x) = typed_pair(b, a, at)?;
            (x, y)
        }
        _ => return Err(Unsupported::new("operands that are not numbers", at).into()),
    })
}

/// `a op b` for values, by 04 ▸ 6.
pub fn arith<'a>(op: BinOp, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    // A literal beside a typed number compares exactly: `w < 256` with a
    // `u8` `w` is true, where wrapping 256 into `u8` first would make it 0.
    let scaled = |x: &Value, n: i64| (i128::from(x.raw()), i128::from(n) << x.ty().frac());
    match (a, b) {
        (Val::IntLit(x), Val::IntLit(y)) => fold(op, *x, *y, at),
        (Val::Num(x), Val::IntLit(n)) if op.compares() && x.ty() != Scalar::Bool => {
            let (l, r) = scaled(x, *n);
            Ok(compare(op, l, r))
        }
        (Val::IntLit(n), Val::Num(x)) if op.compares() && x.ty() != Scalar::Bool => {
            let (r, l) = scaled(x, *n);
            Ok(compare(op, l, r))
        }
        (Val::Vec2(ax, ay), Val::Vec2(bx, by)) => {
            let x = ldh_tables::binop(op, *ax, *bx).map_err(|e| Fault::arith(e, at))?;
            let y = ldh_tables::binop(op, *ay, *by).map_err(|e| Fault::arith(e, at))?;
            Ok(match op {
                BinOp::Eq => Val::Num(Value::bool(x.raw() == 1 && y.raw() == 1)),
                BinOp::Ne => Val::Num(Value::bool(x.raw() == 1 || y.raw() == 1)),
                _ => Val::Vec2(x, y),
            })
        }
        (Val::Vec2(x, y), s) => {
            let (x, s1) = typed_pair(&Val::Num(*x), s, at)?;
            let (y, s2) = typed_pair(&Val::Num(*y), s, at)?;
            let x = ldh_tables::binop(op, x, s1).map_err(|e| Fault::arith(e, at))?;
            let y = ldh_tables::binop(op, y, s2).map_err(|e| Fault::arith(e, at))?;
            // The component type stays the v2's: `pos + d * 16` is a v2.
            Ok(Val::Vec2(x, y))
        }
        // A scalar first: `16 * d` is `d * 16`, in its own order. 04 ▸ 6
        // gives a vector no other operator after a scalar; `64 / p` is
        // for the checker to refuse (leaf 1RMWGH).
        (s, Val::Vec2(x, y)) if op == BinOp::Mul => {
            let (s1, x) = typed_pair(s, &Val::Num(*x), at)?;
            let (s2, y) = typed_pair(s, &Val::Num(*y), at)?;
            let x = ldh_tables::binop(op, s1, x).map_err(|e| Fault::arith(e, at))?;
            let y = ldh_tables::binop(op, s2, y).map_err(|e| Fault::arith(e, at))?;
            Ok(Val::Vec2(x, y))
        }
        (Val::Num(_) | Val::IntLit(_) | Val::FixedLit(_), Val::Vec2(..)) => Err(Unsupported::new(
            "a scalar before a vector under an operator other than `*` (04 ▸ 6 defines none)",
            at,
        )
        .into()),
        (Val::Actor(x), Val::Actor(y)) if matches!(op, BinOp::Eq | BinOp::Ne) => {
            Ok(Val::Num(Value::bool((x == y) == (op == BinOp::Eq))))
        }
        _ => {
            let (x, y) = typed_pair(a, b, at)?;
            ldh_tables::binop(op, x, y)
                .map(Val::Num)
                .map_err(|e| Fault::arith(e, at))
        }
    }
}

/// `l op r` for a comparison `op`, on exact values.
fn compare(op: BinOp, l: i128, r: i128) -> Val<'static> {
    Val::Num(Value::bool(match op {
        BinOp::Lt => l < r,
        BinOp::Le => l <= r,
        BinOp::Gt => l > r,
        BinOp::Ge => l >= r,
        BinOp::Eq => l == r,
        _ => l != r,
    }))
}

/// `a +| b` and `a -| b` (04 ▸ 6, saturating). Two literals saturate in
/// the smallest type both fit, unsigned where neither is negative, the type
/// an untyped local of them takes (rulings ▸ Fifty-first round 9; 03 ▸
/// Inference): `250 +| 10` is a `u8` 255.
pub fn saturate<'a>(op: SatOp, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    if let (Val::IntLit(x), Val::IntLit(y)) = (a, b) {
        let (lo, hi) = ((*x).min(*y), (*x).max(*y));
        let widths = if lo >= 0 {
            [Scalar::U8, Scalar::U16, Scalar::U32]
        } else {
            [Scalar::I8, Scalar::I16, Scalar::I32]
        };
        let s = widths
            .into_iter()
            .find(|s| s.lo() <= lo && hi <= s.hi())
            .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at))?;
        let (x, y) = (to_scalar(a, s, at)?, to_scalar(b, s, at)?);
        return ldh_tables::saturating(op, x, y)
            .map(Val::Num)
            .map_err(|e| Fault::arith(e, at));
    }
    let (x, y) = typed_pair(a, b, at)?;
    ldh_tables::saturating(op, x, y)
        .map(Val::Num)
        .map_err(|e| Fault::arith(e, at))
}

/// What a literal shifted by a count that is no constant stops with. The
/// checker refuses it (rulings ▸ Fifty-first round 7: its type is written,
/// `(255 as u8) << c`), so only an unchecked program gets here.
pub const LITERAL_SHIFT: &str = "a literal shifted by a count that is not a constant, whose type must be written: (255 as u8) << c (rulings ▸ Fifty-first round 7)";

/// `v << n` or `v >> n`: the left operand's type, the count never masked,
/// and a count at or past the width giving 0, or the sign for `>>` (04 ▸
/// 6, shifts; rulings ▸ Fiftieth round 9). A literal shifted by a typed
/// count has no type to shift in: eval.rs ▸ literal_shift gives it the one
/// the checker found (a constant count it folded, a literal-only local's
/// type), and anything else stops with a typed Unsupported, never a guess
/// at its context's type.
pub fn shift<'a>(left: bool, v: &Val<'a>, count: &Val<'a>, at: &str) -> R<Val<'a>> {
    let n = count.int(at)?;
    let n = u32::try_from(n).map_err(|_| Unsupported::new("a negative shift count", at))?;
    match (v, count) {
        (Val::Num(x), _) => Ok(Val::Num(if left { shl(*x, n) } else { shr(*x, n) })),
        (Val::IntLit(x), Val::IntLit(_)) => exact_shift(left, *x, n, at),
        (Val::IntLit(_), _) => Err(Unsupported::new(LITERAL_SHIFT, at).into()),
        _ => Err(Unsupported::new("a shift of a value that is not an integer", at).into()),
    }
}

/// `x << n` (`left`) or `x >> n` on literals alone: exact (04 ▸ 6), as
/// `fold` is, so a value past 64 bits is a limit, not a wrap.
pub fn exact_shift(left: bool, x: i64, n: u32, at: &str) -> R<Val<'static>> {
    if !left {
        return Ok(Val::IntLit(x >> n.min(63)));
    }
    let wide = if n < 64 {
        i128::from(x) << n
    } else {
        i128::from(x != 0) << 64
    };
    i64::try_from(wide)
        .map(Val::IntLit)
        .map_err(|_| Fault::limit(Limit::LiteralOverflow, at))
}
