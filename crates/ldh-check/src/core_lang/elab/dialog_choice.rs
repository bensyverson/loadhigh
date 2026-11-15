//! A `dialog`'s `choice` (rulings ▸ Eighty-seventh round 3; question 498):
//! a list of texts. A list literal, or an array rule of literal bounds, is
//! checked `Exactly(text[N])`, N its own length, so each item is shown
//! text, as a menu's is, and an array rule of other bounds is as long as
//! they are, constants (`0..N`), else D-ANNOTATION-NEEDED; any other value
//! must be of a list-of-texts type, else D-TYPE-MISMATCH.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Type};

use super::super::tree::{Expr, ExprKind};
use super::array_rule::{RuleLen, literal_len};
use super::{Elab, Reported, Site, Want};

/// What 08's message names as the place's type.
const WANT: &str = "a list of texts";

impl<'a> Elab<'a, '_> {
    /// `choice c` of a `dialog`.
    pub(super) fn dialog_choice(&mut self, c: &Expr<'a>) -> Result<Typed, Reported> {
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
}
