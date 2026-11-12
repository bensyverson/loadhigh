//! The forms typed by their position's expectation (design part 12 ▸ The
//! sugar table, the elaboration rows; ▸ Positions): `.member`, a tuple, an
//! array literal and an array rule take their type from an `Exactly` want,
//! and a call passes it to a generic built-in's literal argument and to
//! `rand`'s bounds. Each returns a value `check` then fits to the want, so
//! an optional place (`Mood?`) is typed by its value type and `fit` adds
//! the `Some`.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};

use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported, Site, Val, Want};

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
            _ => self.form(e),
        }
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
