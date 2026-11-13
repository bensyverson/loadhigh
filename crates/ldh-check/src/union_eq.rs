//! D-UNION-EQUALITY: `==` and `!=` on a union are refused; a union is
//! tested with `is` and `match` (03 ▸ Records; rulings ▸ Twelfth round 2,
//! Fortieth round 2). The remedy writes the `is` test the comparison meant,
//! of the side that is not the variant.
//!
//! These functions sit on the cycle of a chain of nested calls
//! (`g(a == g(a == …))`, tests/depth.rs): each types the other side first
//! and only then calls [`Checker::union_equality`], whose strings are
//! built after the recursion has returned.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, LitKind};

use crate::check::Checker;
use crate::implicit::Members;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The right side `rhs` of comparison `b`, whose left side is typed
    /// `l`: typed against `l` (`m == .calm`), or, where either side is a
    /// union, D-UNION-EQUALITY (a variant on the right is typed without
    /// its payload rule, [`Checker::expr_quietly`]).
    #[inline(never)]
    pub(crate) fn compared(&mut self, b: BinExpr<'a>, rhs: Expr<'a>, l: &Ty) -> Ty {
        let r = if matches!(l, Ty::Union(_)) || self.is_variant(rhs) {
            self.expr_quietly(rhs, l)
        } else {
            self.expr_expecting(rhs, l)
        };
        if self.union_equality(b, [(b.lhs(), l), (Some(rhs), &r)]) {
            return Ty::Unknown;
        }
        r
    }

    /// `.calm == m` or `Act.Idle == a`, variant `lhs` on the left of
    /// comparison `b`: the right side is typed first and the variant
    /// against it (rulings ▸ Twenty-fifth round 1), and D-UNION-EQUALITY
    /// reported where either is a union, the right side its subject. A
    /// variant on the right too is typed as quietly as the left one, so the
    /// two orders of one comparison report alike (review rv14 L1).
    #[inline(never)]
    pub(crate) fn member_compared(&mut self, b: BinExpr<'a>, lhs: Expr<'a>, rhs: Expr<'a>) {
        let r = if self.is_variant(rhs) {
            self.expr_quietly(rhs, &Ty::Unknown)
        } else {
            self.expr(rhs)
        };
        let l = self.expr_quietly(lhs, &r);
        self.union_equality(b, [(Some(rhs), &r), (Some(lhs), &l)]);
    }

    /// Whether `e`, parentheses aside, is a variant or member written as a
    /// value: `.V`, `.V(…)`, `Q.V` or `Q.V(…)` for a union `Q`.
    pub(crate) fn is_variant(&self, e: Expr<'a>) -> bool {
        match e {
            Expr::Member(_) => true,
            Expr::Field(f) => self.qualifying_union(f).is_some(),
            Expr::Call(c) => c.callee().is_some_and(|c| self.is_variant(c)),
            Expr::Paren(p) => p.inner().is_some_and(|i| self.is_variant(i)),
            _ => false,
        }
    }

    /// D-UNION-EQUALITY at comparison `b` when either side's type is a
    /// union (else nothing). `sides` are each side and its type, both typed
    /// already: the first is the subject, the side the `is` test reads, the
    /// second the side that may name the variant. Two sides of different
    /// known types are D-TYPE-MISMATCH instead, since no `is` test of one's
    /// variant on the other is legal (review rv14 M2). True when reported.
    #[inline(never)]
    pub(crate) fn union_equality(
        &mut self,
        b: BinExpr<'a>,
        sides: [(Option<Expr<'a>>, &Ty); 2],
    ) -> bool {
        let [(subject, subject_ty), (other, other_ty)] = sides;
        // A union beside `none` is none_operand.rs's one D-TYPE-MISMATCH
        // (review rv63 F4: two errors for one mistake).
        let none = |e: Option<Expr<'a>>| {
            e.is_some_and(|e| crate::mismatch::is_none(crate::operand_ifs::unparen(e)))
        };
        if none(subject) || none(other) {
            return false;
        }
        let u = match (subject_ty, other_ty) {
            (Ty::Union(u), _) | (_, Ty::Union(u)) => u.as_str(),
            _ => return false,
        };
        let subject_text = subject.map_or("", |e| e.syntax().text());
        if self.mismatch(subject_ty, other_ty).is_some() {
            self.compared_mismatch(subject_ty, subject_text, other_ty, other);
            return true;
        }
        let both_variants = subject.is_some_and(|s| self.is_variant(s));
        let variant = other.and_then(|o| self.variant_named(o, u));
        let is_test = format!("{subject_text} is .{}", variant.unwrap_or("Variant"));
        let test = if b.op() == Some(BinOp::Ne) {
            format!("!({is_test})")
        } else {
            is_test
        };
        let op = b.op_token().map_or("", |t| t.text(b.0.source));
        let d = self.diagnostic(
            Code::UnionEquality,
            b.0.range().0,
            b.0.range().1,
            &[
                ("expr", b.0.text()),
                ("ty", u),
                ("op", op),
                ("test", &test),
                ("subject", subject_text),
            ],
        );
        // Two variants written out leave no value to test; a union with no
        // payload has nothing for a match to read.
        let d = if both_variants {
            d.with_remedy(format!("test a value of {u} with is, or match on it"))
        } else if self.union_has_payload(u) {
            d
        } else {
            d.with_remedy(format!("write {test}, or match on {subject_text}"))
        };
        self.out.diags.push(d);
        true
    }

    /// D-TYPE-MISMATCH at `other`, compared with `subject` of another type.
    fn compared_mismatch(&mut self, want: &Ty, subject: &str, got: &Ty, other: Option<Expr<'a>>) {
        let Some(other) = other else {
            return;
        };
        let (start, end) = other.syntax().range();
        let place = format!("a comparison with {subject}");
        if !crate::shadow::ON {
            self.report(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want.to_string()),
                    ("place", &place),
                    ("got", &got.to_string()),
                    ("expr", other.syntax().text()),
                ],
            );
        }
    }

    /// Whether some variant of union `u` has a payload.
    pub(crate) fn union_has_payload(&self, u: &str) -> bool {
        self.syms
            .unions
            .get(u)
            .is_some_and(|vs| vs.iter().any(|v| !v.fields.is_empty()))
    }

    /// The variant of union `u` that `e` names, when it is `.V`, `Q.V` or
    /// either with a payload, and `u` has it; or a bare name that spells a
    /// variant of `u` in any case, as `c == back` means `.Back` (04 ▸
    /// Menus; review rv14 L2).
    fn variant_named(&self, e: Expr<'a>, u: &str) -> Option<&'a str> {
        let spelled = |text: &str| {
            self.syms
                .unions
                .get(u)?
                .iter()
                .find(|v| v.name.eq_ignore_ascii_case(text))
                .map(|v| v.name)
        };
        let name = match e {
            Expr::Name(n) => return spelled(n.name()?.text),
            // `back` is a literal word, never a name.
            Expr::Literal(l) if l.kind() == LitKind::Back => return spelled(l.text()),
            Expr::Member(m) => m.name()?,
            Expr::Field(f) => {
                if self.qualifying_union(f)? != u {
                    return None;
                }
                f.name()?
            }
            Expr::Call(c) => return self.variant_named(c.callee()?, u),
            Expr::Paren(p) => return self.variant_named(p.inner()?, u),
            _ => return None,
        };
        self.has_member(Members::Union(u), name.text)
            .then_some(name.text)
    }
}
