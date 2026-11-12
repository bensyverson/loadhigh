//! Fixed-point literals before a type meets them (04 ▸ 6, the literal row:
//! "On literals alone an operation is exact, within 64 bits"; review rv38
//! F1). A written literal is its nearest 256th, ties away from zero, as
//! `ldh fix` rewrites it (W-INEXACT-LITERAL), so the program means the same
//! before and after the fix; operations on such values are exact
//! fractions, and the result rounds to its nearest 256th, the same way,
//! only where a place or a typed partner gives it a type.

use ldh_tables::{BinOp, Scalar, Value, fixed_literal};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};

/// A fixed-point literal not yet given a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedLit<'a> {
    /// As written: `fx` unless it meets a `px`.
    Written(&'a str),
    /// Computed from literals alone, exactly.
    Exact(Ratio),
}

/// An exact fraction in lowest terms, the denominator positive; both parts
/// within 64 bits (past that is [`Limit::LiteralOverflow`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    num: i64,
    den: i64,
}

/// What an exact fixed-point value stops with in an integer place: the
/// checker refuses it (D-MIXED-TYPES), so only an unchecked program gets here.
const INTEGER_PLACE: &str = "a fixed-point literal for an integer place";

/// What a fixed-point literal its type cannot hold stops with, as
/// [`crate::value::LITERAL_RANGE`] does for any literal.
const FIXED_RANGE: &str =
    "a fixed-point literal its type cannot hold, which the checker refuses (D-LITERAL-RANGE)";

impl Ratio {
    /// The integer `n`, exactly.
    pub fn int(n: i64) -> Ratio {
        Ratio { num: n, den: 1 }
    }

    /// `num / den` in lowest terms; past 64 bits a limit.
    fn new(num: i128, den: i128, at: &str) -> R<Ratio> {
        if den == 0 {
            return Err(DebugCheck::DivisionByZero.into());
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()).max(1) as i128;
        let sign = if den < 0 { -1 } else { 1 };
        let (num, den) = (sign * num / g, sign * den / g);
        match (i64::try_from(num), i64::try_from(den)) {
            (Ok(num), Ok(den)) => Ok(Ratio { num, den }),
            _ => Err(Fault::limit(Limit::LiteralOverflow, at)),
        }
    }

    fn parts(self) -> (i128, i128) {
        (i128::from(self.num), i128::from(self.den))
    }

    /// `-self`.
    pub fn neg(self, at: &str) -> R<Ratio> {
        let (n, d) = self.parts();
        Ratio::new(-n, d, at)
    }

    /// The value in 256ths, nearest, ties away from zero.
    fn raw(self) -> i128 {
        let (n, d) = self.parts();
        let scaled = n * 256;
        let (q, r) = (scaled / d, scaled % d);
        if 2 * r.abs() >= d {
            q + scaled.signum()
        } else {
            q
        }
    }
}

impl FixedLit<'_> {
    /// The literal's exact value: a written one is its nearest 256th. A
    /// written literal no fixed-point type holds has none, which the
    /// checker refuses.
    pub fn exact(self, at: &str) -> R<Ratio> {
        match self {
            FixedLit::Exact(r) => Ok(r),
            FixedLit::Written(text) => fixed_literal(text, Scalar::Px)
                .map_err(|_| Fault::from(Unsupported::new(FIXED_RANGE, at)))
                .and_then(|l| Ratio::new(i128::from(l.raw), 256, at)),
        }
    }

    /// The literal as a value of `ty`: its nearest 256th, which `ty` must
    /// hold; never wrapped, since a value no source wrote would run.
    pub fn typed(self, ty: Scalar, at: &str) -> R<Value> {
        if !ty.fixed() {
            return Err(Unsupported::new(INTEGER_PLACE, at).into());
        }
        let raw = self.exact(at)?.raw();
        if raw < i128::from(ty.lo()) || raw > i128::from(ty.hi()) {
            return Err(Unsupported::new(FIXED_RANGE, at).into());
        }
        Ok(Value::new(raw as i64, ty))
    }
}

/// `a op b` on fixed-point literals alone, exactly (an integer literal
/// beside one, which the checker refuses as D-MIXED-TYPES, is its exact
/// value too): a comparison is a `bool`, anything else a literal again.
#[inline(never)]
pub fn fold(op: BinOp, a: Ratio, b: Ratio, at: &str) -> R<Ratio> {
    let ((an, ad), (bn, bd)) = (a.parts(), b.parts());
    // Each part is within 64 bits, so each product is within 128 bits; only
    // a sum of two can pass it.
    let (l, r) = (an * bd, bn * ad);
    let over = || Fault::limit(Limit::LiteralOverflow, at);
    match op {
        BinOp::Add => Ratio::new(l.checked_add(r).ok_or_else(over)?, ad * bd, at),
        BinOp::Sub => Ratio::new(l.checked_sub(r).ok_or_else(over)?, ad * bd, at),
        BinOp::Mul => Ratio::new(an * bn, ad * bd, at),
        BinOp::Div => Ratio::new(l, r, at),
        // `a - b·trunc(a / b)`: the remainder takes the dividend's sign, as
        // `%` does on every type (04 ▸ 6, Rounding). Over the common
        // denominator `ad·bd` that is `l - r·trunc(l / r)`.
        BinOp::Rem if r == 0 => Err(DebugCheck::DivisionByZero.into()),
        BinOp::Rem => Ratio::new(l % r, ad * bd, at),
        _ => Err(Unsupported::new("a bitwise operator on fixed-point literals", at).into()),
    }
}

/// `a op b` for a comparison `op`, exactly.
pub fn compare(op: BinOp, a: Ratio, b: Ratio) -> bool {
    let ((an, ad), (bn, bd)) = (a.parts(), b.parts());
    let (l, r) = (an * bd, bn * ad);
    match op {
        BinOp::Lt => l < r,
        BinOp::Le => l <= r,
        BinOp::Gt => l > r,
        BinOp::Ge => l >= r,
        BinOp::Eq => l == r,
        _ => l != r,
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
