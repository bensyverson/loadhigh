//! A fixed-point literal beside an `fx` or a `px` takes that type, which
//! must hold it (04 §6, the literal row; review rv36 F1: `f + 200.0`
//! checked clean where `f + 200` was D-LITERAL-RANGE, and the interpreter
//! stopped on it). A fixed-point literal's type carries no value, so the
//! value is read from its text, as a place reads one (write.rs ▸
//! check_value): a fold of fixed-point literals, `f + (100.0 + 100.0)`, is
//! not judged.

use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::literal_scan::{Lit, literal};
use crate::ty::{Arith, Ty, component, scaled};
use crate::write::holds_fixed;

impl<'a> Checker<'a, '_> {
    /// D-LITERAL-RANGE at either operand of `b` (typed `l` and `r`, under
    /// `op`, not a comparison, whose literals literal_fit.rs judges) that is
    /// a fixed-point literal the other operand's type does not hold.
    /// Whether it reported.
    #[inline(never)]
    pub(crate) fn fixed_literal_operands(
        &mut self,
        b: BinExpr<'a>,
        l: &Ty,
        r: &Ty,
        op: Arith,
    ) -> bool {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return false;
        };
        let op_text = b.op_token().map_or("", |t| t.text(b.0.source));
        let place = format!("an operand of {op_text}");
        self.fixed_literal_operand(lhs, l, r, op, &place)
            || self.fixed_literal_operand(rhs, r, l, op, &place)
    }

    /// D-LITERAL-RANGE at `lit`, of type `t`, where it is a fixed-point
    /// literal that the type it takes beside `other` under `op` does not
    /// hold: `other`'s own, or a vector's component under `*` or `/`.
    /// Whether it reported.
    pub(crate) fn fixed_literal_operand(
        &mut self,
        lit: Expr<'a>,
        t: &Ty,
        other: &Ty,
        op: Arith,
        place: &str,
    ) -> bool {
        let Some(ty) = fixed_partner(t, other, op) else {
            return false;
        };
        let Some(Lit::Fixed(num, _)) = literal(lit, false) else {
            return false;
        };
        if holds_fixed(&ty, num) != Some(false) {
            return false;
        }
        self.literal_beside_fixed(lit, &ty, place);
        true
    }
}

/// The fixed-point type a literal of type `t` takes beside `other` under
/// `op`, where `t` is a fixed-point literal's and `other` gives it one.
fn fixed_partner(t: &Ty, other: &Ty, op: Arith) -> Option<Ty> {
    if *t != Ty::FixedLit {
        return None;
    }
    match other.numeric() {
        f @ (Ty::Fx | Ty::Px) => Some(f.clone()),
        v if matches!(op, Arith::Mul | Arith::Div) && scaled(v) => Some(component(v)),
        _ => None,
    }
}
