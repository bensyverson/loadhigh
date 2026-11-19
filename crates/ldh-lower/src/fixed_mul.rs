//! A scalar fixed-point `*` (patterns.md Errata 85): ldh-gb has no
//! fixed-point product, so only a product by a constant 2^-n lowers, as an
//! arithmetic right shift by n, which floors as the product does
//! (ldh-tables arith.rs: `(x × y) >> 8`).

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Op, Operand};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `lhs * rhs` into `dst`, a one- or two-byte `fx` or `px`: one side
    /// folded to 2^-n (0 ≤ n ≤ the fraction bits), the other shifted right
    /// by n in place; any other product is refused by name.
    pub(crate) fn fixed_product(
        &mut self,
        o: &Origin,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        dst: Operand,
    ) -> Result<(), LowerError> {
        let frac = dst.ty().frac();
        let shift_of = |e: &ast::Expr| {
            let raw = crate::fold::fold(self.m.p, e)?.raw();
            let ok = raw > 0 && raw & (raw - 1) == 0 && raw <= 1 << frac;
            ok.then(|| (frac - raw.trailing_zeros()) as u8)
        };
        let (value, n) = match (shift_of(rhs), shift_of(lhs)) {
            (Some(n), _) => (lhs, n),
            (None, Some(n)) => (rhs, n),
            (None, None) => {
                return Err(self.unsupported(
                    "a fixed-point `*` but by a constant power of two at most 1",
                    o,
                ));
            }
        };
        self.expr_into(value, dst.clone())?;
        self.op(
            o,
            Op::Shift {
                dst,
                left: false,
                n,
            },
        );
        Ok(())
    }
}
