//! D-UNION-EQUALITY: `==` and `!=` on a union are refused; a union is
//! tested with `is` and `match` (03 ▸ Records; rulings ▸ Twelfth round 2,
//! Fortieth round 2). The remedy writes the `is` test the comparison meant.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr};

use crate::check::Checker;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The right side `rhs` of comparison `b`, whose left side is typed
    /// `l`: typed against `l` (`m == .calm`), or, where `l` is a union,
    /// D-UNION-EQUALITY. Out of line, so binary.rs's frames, which a chain
    /// of nested calls repeats, stay small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn compared(&mut self, b: BinExpr<'a>, rhs: Expr<'a>, l: &Ty) -> Ty {
        if self.union_equality(b, b.lhs(), l, Some(rhs)) {
            return Ty::Unknown;
        }
        self.expr_expecting(rhs, l)
    }

    /// `.calm == m`, member `lhs` on the left of comparison `b`: the right
    /// side is typed first and the member against it, or, where the right
    /// side is a union, D-UNION-EQUALITY (rulings ▸ Twenty-fifth round 1).
    #[inline(never)]
    pub(crate) fn member_compared(&mut self, b: BinExpr<'a>, lhs: Expr<'a>, rhs: Expr<'a>) {
        let r = self.expr(rhs);
        if !self.union_equality(b, Some(rhs), &r, Some(lhs)) {
            self.expr_expecting(lhs, &r);
        }
    }

    /// The comparison `b`, one side typed `subject_ty` (a union, else
    /// nothing is reported): the other side is typed against it without
    /// its payload rule, and D-UNION-EQUALITY is reported at `b`. True when
    /// reported, the other side then typed. Out of line: a comparison may
    /// stand in each of a chain of nested calls (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn union_equality(
        &mut self,
        b: BinExpr<'a>,
        subject: Option<Expr<'a>>,
        subject_ty: &Ty,
        other: Option<Expr<'a>>,
    ) -> bool {
        let Ty::Union(u) = subject_ty else {
            return false;
        };
        if let Some(o) = other {
            self.expr_quietly(o, subject_ty);
        }
        let subject_text = subject.map_or("", |e| e.syntax().text());
        let variant = other.and_then(|o| self.variant_named(o));
        let is_test = format!("{subject_text} is .{}", variant.unwrap_or("Variant"));
        let test = if b.op() == Some(BinOp::Ne) {
            format!("!({is_test})")
        } else {
            is_test
        };
        let op = b.op_token().map_or("", |t| t.text(b.0.source));
        self.report_at(
            Code::UnionEquality,
            b.0,
            &[
                ("expr", b.0.text()),
                ("ty", u),
                ("op", op),
                ("test", &test),
                ("subject", subject_text),
            ],
        );
        true
    }

    /// The variant `e` names when it is `.V` or `Q.V` for a union `Q`.
    fn variant_named(&self, e: Expr<'a>) -> Option<&'a str> {
        match e {
            Expr::Member(m) => m.name().map(|n| n.text),
            Expr::Field(f) => {
                self.qualifying_union(f)?;
                f.name().map(|n| n.text)
            }
            Expr::Paren(p) => self.variant_named(p.inner()?),
            _ => None,
        }
    }
}
