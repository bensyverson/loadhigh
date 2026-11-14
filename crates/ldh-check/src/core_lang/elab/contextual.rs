//! The forms typed by their position's expectation (design part 12 ▸ The
//! sugar table, the elaboration rows; ▸ Positions): `.member`, a tuple, an
//! array literal and an array rule take their type from an `Exactly` want,
//! and a call passes it to a generic built-in's literal argument and to
//! `rand`'s bounds. Each returns a value `check` then fits to the want, so
//! an optional place (`Mood?`) is typed by its value type and `fit` adds
//! the `Some`.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type, UnionId};

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind, Ident};
use super::{Elab, Reported, Site, Val, Want};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn contextual(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        match &e.kind {
            ExprKind::Member(m) => self.implicit_member(e.origin, *m, want),
            ExprKind::Tuple(items) => self.tuple(e.origin, items, want),
            ExprKind::List(items) => self.list(e.origin, items, want),
            ExprKind::Rule {
                binder,
                lo,
                hi,
                body,
            } => self.rule(e.origin, *binder, (lo, hi), body, want),
            ExprKind::Call(c) => self.call(c, want),
            ExprKind::Field(..) => self.field_in_context(e, want),
            ExprKind::Name(n) => self.bare_name(e, n, want),
            ExprKind::Unary(ldh_syntax::ast::UnOp::Neg, x)
                if super::operands_unary::vector_literal_into(x, want) =>
            {
                self.negated_vector_literal(e.origin, x, want)
            }
            _ => self.form(e),
        }
    }

    /// `base.f` under `want`. Out of line: `contextual` is on the
    /// nested-call recursion, so its arms stay one call each
    /// (project/gotchas.md).
    #[inline(never)]
    fn field_in_context(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        let ExprKind::Field(base, f) = &e.kind else {
            return self.form(e);
        };
        match self.payload_variant_elsewhere(e.origin, base, f, want) {
            Some(why) => Val::unknown(e.origin, why),
            None => self.field_read(e.origin, base, *f),
        }
    }

    /// `U.V` naming payload variant `V` of union `U` bare where `want`
    /// expects another type: D-TYPE-MISMATCH alone, as for `U.V(…)`
    /// (review rv11 L3: the missing payload is no second error). None
    /// anywhere else, where the member is read as any other.
    #[inline(never)]
    fn payload_variant_elsewhere(
        &mut self,
        origin: Origin,
        base: &Expr<'a>,
        f: &Ident<'a>,
        want: &Want,
    ) -> Option<Reported> {
        let (ExprKind::Name(n), Some((t, _))) = (&base.kind, target(want)) else {
            return None;
        };
        let res = *self.names.by_origin.get(&base.origin)?;
        if res != Res::Item(Def::Union) {
            return None;
        }
        let ty = Type::Union(UnionId(self.decls.unions.id(n)?));
        let (_, fields) = self.decls.variant(&ty, f.text)?;
        if fields.is_empty() || *t == ty {
            return None;
        }
        self.resolved(base.origin, res);
        let got = self.decls.name(&ty);
        Some(self.construction_mismatch(origin, &got, want))
    }

    /// D-ANNOTATION-NEEDED at `origin`, written `name`, where nothing gives
    /// it a type; `example` shows one.
    pub(super) fn needs_annotation(
        &mut self,
        origin: Origin,
        name: &str,
        example: &str,
    ) -> Reported {
        let d = self.catalog(
            Code::AnnotationNeeded,
            origin,
            &[
                ("name", name),
                ("why", "nothing here expects a type"),
                ("example", example),
            ],
        );
        self.report(d)
    }

    /// D-TYPE-MISMATCH for a construction written `text` at `origin`,
    /// found `got` (`a tuple`), where `want` expects another type.
    pub(super) fn construction_mismatch(
        &mut self,
        origin: Origin,
        got: &str,
        want: &Want,
    ) -> Reported {
        let (want_text, site) = match want {
            Want::Exactly(t, s) => (self.decls.name(t), s),
            Want::Bool(s) => ("bool".to_owned(), s),
            Want::Integer(s) => ("an integer".to_owned(), s),
            Want::Unsigned(s) => ("an unsigned integer".to_owned(), s),
            Want::Nothing => {
                return self.defect(origin, "a construction mismatch with no want".to_owned());
            }
        };
        let text = self.text(origin);
        let d = self
            .catalog(
                Code::TypeMismatch,
                origin,
                &[
                    ("want", &want_text),
                    ("place", &site.place),
                    ("got", got),
                    ("expr", text),
                ],
            )
            .with_remedy(format!(
                "write a value of {want_text}, or change the declaration"
            ));
        self.report(d)
    }
}

/// The type an `Exactly` want gives a construction: its value type where
/// it is optional (`fit` adds the `Some`).
pub(super) fn target(want: &Want) -> Option<(&Type, &Site)> {
    match want {
        Want::Exactly(Type::Optional(t), s) => Some((t, s)),
        Want::Exactly(t, s) => Some((t, s)),
        _ => None,
    }
}
