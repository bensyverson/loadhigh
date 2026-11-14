//! Two arithmetic forms 04 §6 gives no result (review rv22, leaf
//! `1RMWGH`): a scalar before a vector under `/` or `-` (rulings ▸
//! Forty-ninth round 15, question 291), D-TYPE-MISMATCH, and literal
//! arithmetic whose exact value is past 64 bits, D-LITERAL-RANGE.
//! `16 * d`, a scalar times a vector, is legal and not refused here.

use ldh_syntax::ast::BinExpr;

use crate::check::Checker;
use crate::ty::{Arith, Ty};

impl<'a> Checker<'a, '_> {
    /// Whether `b`, `l op r`, puts a scalar before a `v2` or `vel2` under
    /// `/` or `-`, which 04 §6 gives no result (the elaborator's
    /// D-TYPE-MISMATCH).
    pub(crate) fn scalar_before_vector(
        &mut self,
        b: BinExpr<'a>,
        l: &Ty,
        r: &Ty,
        op: Arith,
    ) -> bool {
        let scalar = matches!(
            l.numeric(),
            Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
        );
        let vector = matches!(r, Ty::V2 | Ty::Vel2);
        let sides = b.lhs().is_some() && b.rhs().is_some();
        sides && scalar && vector && matches!(op, Arith::Div | Arith::Sub)
    }
}
