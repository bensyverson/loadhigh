//! A scalar fixed-point `*` or `*%` (ldh-tables arith.rs: `(x × y) >> 8`,
//! which floors): by a constant 2^-n (patterns.md Errata 88), an
//! arithmetic right shift by n, which floors as the product does; any
//! other product a `Bin` `Mul`, math32.asm's four-byte product (Errata
//! 153). The two wrap alike: the ROM keeps the product's low bits.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Arith, Op, Operand};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `lhs * rhs` into `dst`, an `fx` or a `px`: one side folded to 2^-n
    /// (0 ≤ n ≤ the fraction bits) shifts the other right by n in place;
    /// else the product.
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
                let (a, b) = self.operands(lhs, rhs)?;
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Mul,
                        dst,
                        a,
                        b,
                    },
                );
                return Ok(());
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
