//! Fixed-point literals folded exactly (04:82, Revision 94): a written
//! literal is its nearest 256th; an operation on literals alone is an
//! exact fraction, and rounds to its nearest 256th, ties away from zero,
//! only where a place or a typed partner gives it a type.
//!
//! ldh-interp's fixed_lit.rs computes the same fractions for the
//! interpreter; both should move to ldh-tables, the one source of the
//! arithmetic, so the two cannot drift.

use ldh_tables::BinOp;

use super::work::Fixed;

/// An exact fraction in lowest terms, the denominator positive, both parts
/// within 64 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Ratio {
    num: i64,
    den: i64,
}

/// Why a fold has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoldError {
    DivisionByZero,
    /// A part past 64 bits.
    Overflow,
}

impl Ratio {
    pub fn int(n: i64) -> Ratio {
        Ratio { num: n, den: 1 }
    }

    /// A value of `raw` 256ths.
    pub fn of_raw(raw: i64) -> Ratio {
        Ratio::new(i128::from(raw), 256).unwrap_or(Ratio { num: raw, den: 256 })
    }

    fn new(num: i128, den: i128) -> Result<Ratio, FoldError> {
        if den == 0 {
            return Err(FoldError::DivisionByZero);
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()).max(1) as i128;
        let sign = if den < 0 { -1 } else { 1 };
        let (num, den) = (sign * num / g, sign * den / g);
        match (i64::try_from(num), i64::try_from(den)) {
            (Ok(num), Ok(den)) => Ok(Ratio { num, den }),
            _ => Err(FoldError::Overflow),
        }
    }

    fn parts(self) -> (i128, i128) {
        (i128::from(self.num), i128::from(self.den))
    }

    pub fn neg(self) -> Result<Ratio, FoldError> {
        let (n, d) = self.parts();
        Ratio::new(-n, d)
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    /// The value as a fixed-point literal: its nearest 256th, ties away
    /// from zero, `i64::MAX` past every type. Exact, so it draws no
    /// W-INEXACT-LITERAL: a fold has no text `ldh fix` could rewrite.
    pub fn fixed(self) -> Fixed {
        let (n, d) = self.parts();
        let scaled = n * 256;
        let (q, r) = (scaled / d, scaled % d);
        let raw = if 2 * r.abs() >= d {
            q + scaled.signum()
        } else {
            q
        };
        let raw = i64::try_from(raw).unwrap_or(i64::MAX);
        Fixed {
            raw,
            exact: true,
            neighbor: raw,
        }
    }
}

/// As Core prints a folded constant: `1000.0`, or `1/3` where it is no
/// whole number.
impl std::fmt::Display for Ratio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.den == 1 {
            write!(f, "{}.0", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

/// `a op b` on two exact values, for `+ - * /`; a comparison is `Ok` of
/// whether it holds, as a 1 or 0 fraction. None for any other operator.
pub(crate) fn fold(op: BinOp, a: Ratio, b: Ratio) -> Option<Result<Ratio, FoldError>> {
    let ((an, ad), (bn, bd)) = (a.parts(), b.parts());
    let (l, r) = (an * bd, bn * ad);
    let over = FoldError::Overflow;
    Some(match op {
        BinOp::Add => l
            .checked_add(r)
            .ok_or(over)
            .and_then(|n| Ratio::new(n, ad * bd)),
        BinOp::Sub => l
            .checked_sub(r)
            .ok_or(over)
            .and_then(|n| Ratio::new(n, ad * bd)),
        BinOp::Mul => Ratio::new(an * bn, ad * bd),
        BinOp::Div => Ratio::new(l, r),
        op if op.compares() => Ok(Ratio::int(i64::from(compare(op, l, r)))),
        _ => return None,
    })
}

fn compare(op: BinOp, l: i128, r: i128) -> bool {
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
