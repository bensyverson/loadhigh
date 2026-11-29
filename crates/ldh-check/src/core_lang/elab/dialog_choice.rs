//! A `dialog`'s `choice` (rulings ▸ Eighty-seventh round 3; question 498):
//! an array of texts, never a ring (question 548 (a)), and never an empty
//! one (question 531 (b): `menu []` is refused, and a choice only B could
//! answer is a slip). A list literal, or an array rule of literal bounds,
//! is checked `Exactly(text[N])`, N its own length, so each item is shown
//! text, as a menu's is, and an array rule of other bounds is as long as
//! they are, constants (`0..N`), else D-ANNOTATION-NEEDED; any other value
//! must be of a list-of-texts type, else D-TYPE-MISMATCH.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Origin, Type};

use super::super::tree::{Expr, ExprKind};
use super::array_rule::{RuleLen, literal_len};
use super::{Elab, Reported, Site, Want};

/// What 08's message names as the place's type.
const WANT: &str = "a list of texts";

impl<'a> Elab<'a, '_> {
    /// `choice c` of a `dialog`.
    pub(super) fn dialog_choice(&mut self, c: &Expr<'a>) -> Result<Typed, Reported> {
        let e = self.choice_typed(c)?;
        if matches!(e.ty, Type::Array(_, 0)) {
            return Err(self.empty_choice(c.origin));
        }
        // A dialog in a scene is judged here; a callable's or an actor's is
        // judged by each scene that runs it (callee_rows.rs ▸ callee_draws).
        let _ = self.dialog_choice_widths(&e);
        Ok(e)
    }

    fn choice_typed(&mut self, c: &Expr<'a>) -> Result<Typed, Reported> {
        let site = Site::argument("choice", "dialog");
        let len = match &c.kind {
            ExprKind::List(items) => u32::try_from(items.len()).ok(),
            ExprKind::Rule { lo, hi, .. } => literal_len(lo, hi),
            _ => None,
        };
        if let Some(n) = len {
            let want = Type::Array(Box::new(Type::Text), n);
            return self.checked(c, Want::Exactly(want, site));
        }
        // A rule of other bounds is as long as they are, when they are
        // constants (review rv101 F5).
        if let ExprKind::Rule {
            binder,
            lo,
            hi,
            body,
        } = &c.kind
        {
            let of = (Type::Text, RuleLen::Bounds);
            let v = self.rule_of(c.origin, *binder, (lo, hi), body, of, site);
            self.record(c.origin, &v.work());
            return self.typed(v);
        }
        let v = self.synth(c);
        let e = self.typed(v)?;
        if matches!(&e.ty, Type::Array(t, _) if **t == Type::Text) {
            return Ok(e);
        }
        let got = self.decls.name(&e.ty);
        let text = self.text(c.origin);
        let d = self
            .catalog(
                Code::TypeMismatch,
                c.origin,
                &[
                    ("want", WANT),
                    ("place", &site.place),
                    ("got", &got),
                    ("expr", text),
                ],
            )
            .with_remedy("write a list of texts, as choice [\"YES\", \"NO\"]");
        Err(self.report(d))
    }

    /// D-TYPE-MISMATCH at choice `at`, a list of no texts: a literal, a
    /// rule whose bounds meet, or a value of such a type.
    fn empty_choice(&mut self, at: Origin) -> Reported {
        let place = Site::argument("choice", "dialog").place;
        let d = self
            .catalog(
                Code::TypeMismatch,
                at,
                &[
                    ("want", "a list of one text or more"),
                    ("place", &place),
                    ("got", "an empty list"),
                    ("expr", self.text(at)),
                ],
            )
            .with_remedy("write one option or more, as choice [\"YES\", \"NO\"]");
        self.report(d)
    }
}
