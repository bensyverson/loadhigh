//! A literal shifted by a typed count, which "takes its context's type, as
//! any literal does" (04 ▸ 6, Shifts), and the literal-only operations
//! done on it before that type is known (rv28 F2; question 367 (a)).
//!
//! The checker types such a shift Unknown (ldh-check ty.rs ▸ shift), so its
//! type reaches the interpreter only where the value meets a typed operand
//! or a place, as a plain literal's does. Until then it is kept as the
//! operations written, and done in that type when it arrives: the same
//! result as typing every literal in the subexpression up front, since its
//! operands are literals and counts already evaluated.

use ldh_tables::{BinOp, SatOp, Scalar, Value, bit_not, neg, shl, shr};

use crate::arith::fold;
use crate::error::{Fault, Limit, R, Unsupported};
use crate::value::Val;

/// A literal-only value whose type its context gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contextual {
    Lit(i64),
    /// `v << n` (`left`) or `v >> n`, the count already evaluated.
    Shift {
        left: bool,
        v: Box<Contextual>,
        n: u32,
    },
    Bin(BinOp, Box<Contextual>, Box<Contextual>),
    Sat(SatOp, Box<Contextual>, Box<Contextual>),
    Neg(Box<Contextual>),
    BitNot(Box<Contextual>),
}

impl Contextual {
    /// `v` as a contextual operand, when it is a literal or one already.
    pub fn of(v: &Val<'_>) -> Option<Contextual> {
        match v {
            Val::IntLit(n) => Some(Contextual::Lit(*n)),
            Val::Contextual(c) => Some((**c).clone()),
            _ => None,
        }
    }

    pub fn into_val<'a>(self) -> Val<'a> {
        Val::Contextual(Box::new(self))
    }

    /// The value in its context's type `ty`: every operation done there.
    pub fn at_type(&self, ty: Scalar, at: &str) -> R<Value> {
        let arith = |e| Fault::arith(e, at);
        Ok(match self {
            Contextual::Lit(n) => Value::new(n << ty.frac(), ty),
            Contextual::Shift { left: true, v, n } => shl(v.at_type(ty, at)?, *n),
            Contextual::Shift { left: false, v, n } => shr(v.at_type(ty, at)?, *n),
            Contextual::Bin(op, a, b) => {
                ldh_tables::binop(*op, a.at_type(ty, at)?, b.at_type(ty, at)?).map_err(arith)?
            }
            Contextual::Sat(op, a, b) => {
                ldh_tables::saturating(*op, a.at_type(ty, at)?, b.at_type(ty, at)?)
                    .map_err(arith)?
            }
            Contextual::Neg(v) => neg(v.at_type(ty, at)?),
            Contextual::BitNot(v) => bit_not(v.at_type(ty, at)?).map_err(arith)?,
        })
    }

    /// The value where no type ever comes (a count, an index, a comparison
    /// with a literal, an untyped local): the literal semantics the
    /// interpreter gave before the type was kept, the low 64 bits of a left
    /// shift (which any type keeps), the rest exact.
    pub fn exact(&self, at: &str) -> R<i64> {
        Ok(match self {
            Contextual::Lit(n) => *n,
            Contextual::Shift { left: true, v, n } => {
                let x = v.exact(at)?;
                if *n < 64 { x << n } else { 0 }
            }
            Contextual::Shift { left: false, v, n } => v.exact(at)? >> (*n).min(63),
            Contextual::Bin(op, a, b) => match fold(*op, a.exact(at)?, b.exact(at)?, at)? {
                Val::IntLit(n) => n,
                _ => unreachable!("a contextual value holds no comparison"),
            },
            Contextual::Sat(..) => {
                return Err(Unsupported::new("a saturating operation with no type", at).into());
            }
            Contextual::Neg(v) => v
                .exact(at)?
                .checked_neg()
                .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at))?,
            Contextual::BitNot(v) => !v.exact(at)?,
        })
    }
}
