//! The arithmetic of values over ldh-tables' primitives (04 ▸ 6): literals
//! taking their context's type, folding, shifts and saturation.

use ldh_syntax::ast;
use ldh_tables::one_type::{self, WrapOp};
use ldh_tables::{ArithError, BinOp, SatOp, Scalar, Value, shl, shr};

use crate::error::{DebugCheck, Fault, Limit, OverflowOp, R, Unsupported};
use crate::fixed_lit::{self, FixedLit, Ratio};
use crate::value::{Val, literal_operand, to_scalar};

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

/// The ldh-tables operator for a syntax operator whose operands meet in one
/// type (04 ▸ 6; ldh-tables' one_type).
pub fn table_op(op: ast::BinOp) -> Option<BinOp> {
    use ast::BinOp as S;
    Some(match op {
        S::Add => BinOp::Add,
        S::Sub => BinOp::Sub,
        S::Mul => BinOp::Mul,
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
        S::WrapAdd => wrap(WrapOp::Add, l, r, at),
        S::WrapSub => wrap(WrapOp::Sub, l, r, at),
        S::WrapMul => wrap(WrapOp::Mul, l, r, at),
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

/// Two literals, a fixed-point one among them, folded exactly (04 ▸ 6: on
/// literals alone an operation is exact; review rv38 F1): a comparison is a
/// `bool`, anything else a fixed-point literal that rounds only where a
/// type meets it. An integer literal there is refused (D-MIXED-TYPES), and
/// unchecked it is its exact value.
#[inline(never)]
fn fold_fixed<'a>(op: BinOp, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    let exact = |v: &Val<'a>| match v {
        Val::FixedLit(l) => l.exact(at),
        Val::IntLit(n) => Ok(Ratio::int(*n)),
        _ => Err(Fault::from(Unsupported::new(
            "operands that are not numbers",
            at,
        ))),
    };
    let (x, y) = (exact(a)?, exact(b)?);
    if op.compares() {
        return Ok(Val::Num(Value::bool(fixed_lit::compare(op, x, y))));
    }
    fixed_lit::fold(op, x, y, at).map(|r| Val::FixedLit(FixedLit::Exact(r)))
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
        (Val::Num(x), Val::IntLit(_)) => (*x, literal_operand(b, x.ty(), at)?),
        (Val::IntLit(_), Val::Num(y)) => (literal_operand(a, y.ty(), at)?, *y),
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
        (Val::FixedLit(_), Val::FixedLit(_) | Val::IntLit(_))
        | (Val::IntLit(_), Val::FixedLit(_)) => fold_fixed(op, a, b, at),
        (Val::Num(x), Val::IntLit(n)) if op.compares() && x.ty() != Scalar::Bool => {
            let (l, r) = scaled(x, *n);
            Ok(compare(op, l, r))
        }
        (Val::IntLit(n), Val::Num(x)) if op.compares() && x.ty() != Scalar::Bool => {
            let (r, l) = scaled(x, *n);
            Ok(compare(op, l, r))
        }
        (Val::Vec2(ax, ay), Val::Vec2(bx, by)) => {
            let x = checked(op, *ax, *bx, at)?;
            let y = checked(op, *ay, *by, at)?;
            Ok(match op {
                BinOp::Eq => Val::Num(Value::bool(x.raw() == 1 && y.raw() == 1)),
                BinOp::Ne => Val::Num(Value::bool(x.raw() == 1 || y.raw() == 1)),
                _ => Val::Vec2(x, y),
            })
        }
        (Val::Vec2(x, y), s) => {
            let (x, s1) = typed_pair(&Val::Num(*x), s, at)?;
            let (y, s2) = typed_pair(&Val::Num(*y), s, at)?;
            let x = checked(op, x, s1, at)?;
            let y = checked(op, y, s2, at)?;
            // The component type stays the v2's: `pos + d * 16` is a v2.
            Ok(Val::Vec2(x, y))
        }
        // A scalar first: `16 * d` is `d * 16`, in its own order. 04 ▸ 6
        // gives a vector no other operator after a scalar; `64 / p` is
        // for the checker to refuse (leaf 1RMWGH).
        (s, Val::Vec2(x, y)) if op == BinOp::Mul => {
            let (s1, x) = typed_pair(s, &Val::Num(*x), at)?;
            let (s2, y) = typed_pair(s, &Val::Num(*y), at)?;
            let x = checked(op, s1, x, at)?;
            let y = checked(op, s2, y, at)?;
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
            checked(op, x, y, at).map(Val::Num)
        }
    }
}

/// `x op y` in their one type (ldh-tables' one_type), an overflow the
/// debug check that names `op` and both operands.
fn checked(op: BinOp, x: Value, y: Value, at: &str) -> R<Value> {
    one_type::binop(op, x, y).map_err(|e| overflowed(op, x, y, e, at))
}

/// The fault for `e`, an error from `a op b`: an overflow is
/// [`DebugCheck::Overflow`] naming them, any other error is
/// [`Fault::arith`]'s.
#[inline(never)]
pub fn overflowed(op: BinOp, a: Value, b: Value, e: ArithError, at: &str) -> Fault {
    let op = match op {
        BinOp::Add => OverflowOp::Add,
        BinOp::Sub => OverflowOp::Sub,
        BinOp::Mul => OverflowOp::Mul,
        BinOp::Div => OverflowOp::Div,
        _ => return Fault::arith(e, at),
    };
    overflow_fault(op, a, b.raw(), e, at)
}

/// The fault for `e`, an error from `a op b` (`b` 0 for unary `-`).
pub fn overflow_fault(op: OverflowOp, a: Value, b: i64, e: ArithError, at: &str) -> Fault {
    match e {
        ArithError::Overflow { wrapped } => DebugCheck::Overflow {
            op,
            ty: a.ty(),
            a: a.raw(),
            b,
            wrapped: wrapped.raw(),
        }
        .into(),
        e => Fault::arith(e, at),
    }
}

/// `a +% b`, `a -% b` or `a *% b`: wrapped in the operands' one type (04 ▸
/// 6), never an overflow. Two literals are exact, as every operation on
/// literals alone is.
pub fn wrap<'a>(op: WrapOp, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    if let (Val::IntLit(x), Val::IntLit(y)) = (a, b) {
        return fold(op.plain(), *x, *y, at);
    }
    if let (Val::FixedLit(_) | Val::IntLit(_), Val::FixedLit(_) | Val::IntLit(_)) = (a, b) {
        return fold_fixed(op.plain(), a, b, at);
    }
    let pair = |x: Value, y: Value| one_type::wrapping(op, x, y).map_err(|e| Fault::arith(e, at));
    let row = if op == WrapOp::Mul {
        VectorRow::Scaled
    } else {
        VectorRow::Componentwise
    };
    if let Some(v) = vector_op(row, a, b, at, pair) {
        return v;
    }
    let (x, y) = typed_pair(a, b, at)?;
    pair(x, y).map(Val::Num)
}

/// Which of 04 ▸ 6's vector rows an operator on a vector follows: `+` and
/// `-` take two vectors componentwise, `*` a vector and a scalar in either
/// order, each component by the scalar. A wrapping or saturating operator
/// follows its plain one's row (`*%` is `*`'s, `+|` is `+`'s), as its
/// scalar rows do (04 ▸ 6: "two numeric types being D-MIXED-TYPES as for
/// `+`").
#[derive(Clone, Copy, PartialEq, Eq)]
enum VectorRow {
    Componentwise,
    Scaled,
}

/// What a vector operand under an operator with no row for it stops with;
/// the checker should refuse it (04 ▸ 6 gives none).
const NO_VECTOR_ROW: &str = "a vector under an operator 04 ▸ 6 gives no row for these operands (the checker should refuse it)";

/// `a op b` when either is a vector, `f` the operator on two components (or
/// a component and the scalar), by `row`; None when neither is a vector.
fn vector_op<'a>(
    row: VectorRow,
    a: &Val<'a>,
    b: &Val<'a>,
    at: &str,
    f: impl Fn(Value, Value) -> R<Value>,
) -> Option<R<Val<'a>>> {
    let out = match (row, a, b) {
        (VectorRow::Componentwise, Val::Vec2(ax, ay), Val::Vec2(bx, by)) => {
            f(*ax, *bx).and_then(|x| Ok(Val::Vec2(x, f(*ay, *by)?)))
        }
        (
            VectorRow::Scaled,
            Val::Vec2(x, y),
            s @ (Val::Num(_) | Val::IntLit(_) | Val::FixedLit(_)),
        ) => scaled(*x, *y, |c| {
            typed_pair(&Val::Num(c), s, at).and_then(|(c, s)| f(c, s))
        }),
        (
            VectorRow::Scaled,
            s @ (Val::Num(_) | Val::IntLit(_) | Val::FixedLit(_)),
            Val::Vec2(x, y),
        ) => scaled(*x, *y, |c| {
            typed_pair(s, &Val::Num(c), at).and_then(|(s, c)| f(s, c))
        }),
        (_, Val::Vec2(..), _) | (_, _, Val::Vec2(..)) => {
            Err(Unsupported::new(NO_VECTOR_ROW, at).into())
        }
        _ => return None,
    };
    Some(out)
}

/// A vector whose components are `x` and `y`, each through `f`.
fn scaled<'a>(x: Value, y: Value, f: impl Fn(Value) -> R<Value>) -> R<Val<'a>> {
    Ok(Val::Vec2(f(x)?, f(y)?))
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
        return one_type::saturating(op, x, y)
            .map(Val::Num)
            .map_err(|e| Fault::arith(e, at));
    }
    let pair = |x: Value, y: Value| one_type::saturating(op, x, y).map_err(|e| Fault::arith(e, at));
    if let Some(v) = vector_op(VectorRow::Componentwise, a, b, at, pair) {
        return v;
    }
    let (x, y) = typed_pair(a, b, at)?;
    pair(x, y).map(Val::Num)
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
