//! Comparisons of integers of two types, by value (04 §6): a mixed
//! signedness pair by a sign test (leaf Vr7Xgz), a same-signedness pair
//! widened to the type holding both.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// A comparison's operands in one type, so LIR's `Compare` never meets
    /// two (06 ▸ LIR): integers of two types compare by value (04 §6), the
    /// one pair the checker leaves unconverted, so each widens to the
    /// narrowest type holding both ranges. A constant is retyped, any other
    /// operand cast into a temporary. A pair no type holds (`u32` with a
    /// signed integer) is refused by name.
    pub(crate) fn one_type(
        &mut self,
        a: Operand,
        b: Operand,
        o: &Origin,
    ) -> Result<(Operand, Operand), LowerError> {
        let (x, y) = (a.ty(), b.ty());
        if x == y {
            return Ok((a, b));
        }
        let Some(ty) = holding(x, y) else {
            let what = format!("a meeting of {} and {}", x.name(), y.name());
            return Err(self.unsupported(&what, o));
        };
        let a = self.widen(a, ty, o)?;
        let b = self.widen(b, ty, o)?;
        Ok((a, b))
    }

    pub(crate) fn widen(
        &mut self,
        v: Operand,
        ty: Scalar,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        Ok(match v {
            _ if v.ty() == ty => v,
            Operand::Imm { value, .. } => Operand::Imm { value, ty },
            src => {
                let dst = self.temp_of(ty, o)?;
                self.op(
                    o,
                    Op::Cast {
                        dst: dst.clone(),
                        src,
                    },
                );
                dst
            }
        })
    }

    /// A branch on an unsigned integer against a signed one, by value
    /// (04 §6): a negative signed side is below every unsigned value,
    /// which decides it; else both compare as unsigned at the wider width,
    /// the narrower (non-negative) side widened by `Cast`. Cheaper than
    /// widening both to the type holding both (`u16` with `i8` would be
    /// `i32`), and it reaches `u32` with a signed type, which no type
    /// holds (review rv114 F3; leaf Vr7Xgz).
    pub(crate) fn mixed_compare(
        &mut self,
        op: Compare,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        t: BlockId,
        f: BlockId,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let a = self.expr(lhs)?;
        let b = self.expr(rhs)?;
        let signed_right = b.ty().signed();
        let signed = if signed_right { b.clone() } else { a.clone() };
        let zero = Operand::Imm {
            value: 0,
            ty: signed.ty(),
        };
        // With the signed side negative, the unsigned side is the greater.
        let negative_holds = match op {
            Compare::Ne => true,
            Compare::Gt | Compare::Ge => signed_right,
            Compare::Lt | Compare::Le => !signed_right,
            Compare::Eq => false,
        };
        let unsigned = self.new_block(o);
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Lt,
                    a: signed,
                    b: zero,
                },
                then: if negative_holds { t } else { f },
                otherwise: unsigned,
            },
        );
        self.enter(unsigned);
        let ty = match a.ty().bytes().max(b.ty().bytes()) {
            1 => Scalar::U8,
            2 => Scalar::U16,
            _ => Scalar::U32,
        };
        let a = self.unsigned_as(a, ty, o)?;
        let b = self.unsigned_as(b, ty, o)?;
        let cond = Cond::Compare { op, a, b };
        self.finish(
            o,
            Term::If {
                cond,
                then: t,
                otherwise: f,
            },
        );
        Ok(())
    }
}

impl Lower<'_> {
    /// A non-negative integer `v` as the unsigned type `ty`, at least as
    /// wide: the same bytes, or widened into a temporary.
    fn unsigned_as(&mut self, v: Operand, ty: Scalar, o: &Origin) -> Result<Operand, LowerError> {
        if v.ty().bytes() == ty.bytes() {
            return Ok(retyped(v, ty));
        }
        self.widen(v, ty, o)
    }
}

/// Both integers, one signed and one not.
pub(crate) fn mixed(x: Option<Scalar>, y: Option<Scalar>) -> bool {
    match (x, y) {
        (Some(x), Some(y)) => x.integer() && y.integer() && x.signed() != y.signed(),
        _ => false,
    }
}

/// `o` read as type `ty`, of the same width: the same bytes.
pub(crate) fn retyped(o: Operand, ty: Scalar) -> Operand {
    match o {
        Operand::Imm { value, .. } => Operand::Imm {
            value: value & ((1i64 << (8 * ty.bytes())) - 1),
            ty,
        },
        Operand::Base { offset, .. } => Operand::Base { offset, ty },
        Operand::Saved { offset, .. } => Operand::Saved { offset, ty },
        Operand::Abs { address, .. } => Operand::Abs { address, ty },
        Operand::Tmp { index, .. } => Operand::Tmp { index, ty },
        Operand::Other { offset, .. } => Operand::Other { offset, ty },
        Operand::Ind { ptr, offset, .. } => Operand::Ind { ptr, offset, ty },
        Operand::Single { group, offset, .. } => Operand::Single { group, offset, ty },
    }
}

/// The narrowest type holding every value of the integer types `x` and
/// `y`: the first of 04 §6's order whose range covers both.
pub(crate) fn holding(x: Scalar, y: Scalar) -> Option<Scalar> {
    use Scalar::*;
    if !(x.integer() && y.integer()) {
        return None;
    }
    let (lo, hi) = (x.lo().min(y.lo()), x.hi().max(y.hi()));
    [U8, I8, U16, I16, U32, I32]
        .into_iter()
        .find(|t| t.lo() <= lo && hi <= t.hi())
}
