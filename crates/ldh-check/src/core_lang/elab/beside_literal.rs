//! A side that cannot be typed alone (`rand(a, b)`, a `.member`) beside a
//! literal, under an operator whose result is its operands' type, where
//! the position wants a number (part 12 ▸ Typing, judge 2: `rand` takes
//! its type from its place, or from its operator's partner): the literal
//! has no type of its own to give, so the side takes the place's, as it
//! would standing alone there (`w = rand(0, 300) + 1` with `w: u16`; review
//! rv70 F3). Typed by its partner, the literal's smallest type, `u8`, it
//! drew a false D-LITERAL-RANGE for 300.

use ldh_ir::ast::Type;
use ldh_syntax::ast::{BinOp as SOp, LitKind, UnOp};
use ldh_tables::Scalar;

use super::super::tree::{Expr, ExprKind};
use super::operands::needs_context;
use super::{Elab, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// Whether `e` is such a form under `want`.
    #[inline(never)]
    pub(super) fn beside_literal(e: &Expr<'a>, want: &Want) -> bool {
        let ExprKind::Binary(op, l, r) = &e.kind else {
            return false;
        };
        let same_type = matches!(
            op,
            SOp::Add
                | SOp::Sub
                | SOp::SatAdd
                | SOp::SatSub
                | SOp::WrapAdd
                | SOp::WrapSub
                | SOp::Mul
                | SOp::WrapMul
                | SOp::Div
                | SOp::Rem
                | SOp::BitAnd
                | SOp::BitXor
                | SOp::BitOr
        );
        let number = matches!(want, Want::Exactly(Type::Scalar(s), _) if *s != Scalar::Bool);
        let pair = (needs_context(l) && literal(r)) || (literal(l) && needs_context(r));
        same_type && number && pair
    }

    /// `e`, a form [`Self::beside_literal`] accepts: its context-needing
    /// side checked against `want`'s type, the literal beside it.
    #[inline(never)]
    pub(super) fn literal_partner(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        let (ExprKind::Binary(op, l, r), Want::Exactly(t, _)) = (&e.kind, want) else {
            unreachable!("a form beside_literal accepts")
        };
        let at = self.at(e, *op, l, r);
        let side = Want::Exactly(t.clone(), Site::operand(&at.text, at.misuse()));
        let (lv, rv) = if needs_context(l) {
            let lv = self.number_side(l, &side);
            (lv, self.synth(r))
        } else {
            let lv = self.synth(l);
            (lv, self.number_side(r, &side))
        };
        self.operands(&at, lv, rv)
    }

    /// A side that needs context, beside a literal, under the number type
    /// `side` wants: a `.member` takes no type from a number, which has no
    /// members (`.down + 1`: constructs.rs ▸ member_without_type).
    fn number_side(&mut self, e: &Expr<'a>, side: &Want) -> Val {
        match &e.kind {
            ExprKind::Member(Some(m)) => self.member_no_type(e.origin, *m),
            _ => self.check(e, side),
        }
    }
}

/// A number literal, or its negation.
fn literal(e: &Expr<'_>) -> bool {
    match &e.kind {
        ExprKind::Lit(k, _) => matches!(k, LitKind::Int | LitKind::Fixed),
        ExprKind::Unary(UnOp::Neg, x) => literal(x),
        _ => false,
    }
}
