//! W-WIDENED-LOCAL (rulings ▸ Forty-ninth round 1): a literal-only local
//! (literal_locals.rs) that inference makes a type other than its
//! literals' own, by a step (`var k = 0; k = k - 1`, an `i8`), a typed
//! assignment (`c = w`) or `&c` against an `inout`, is about to be
//! upgraded, and the author is told so: once per local, at its
//! declaration, naming the type chosen last and the statement that chose
//! it, with a fix that writes that type there. A local whose widening is
//! D-ANNOTATION-NEEDED (literal_widen.rs) draws that error in the
//! warning's place, never both.

use ldh_diag::{Code, Diagnostic};

use crate::check::Checker;
use crate::literal_widen::DeclSite;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// W-WIDENED-LOCAL at `site`, its local made `ty` by `cause`, written
    /// at byte `at`; a warning it drew before is replaced.
    #[inline(never)]
    pub(crate) fn widened_local(&mut self, site: &DeclSite, ty: &Ty, cause: &str, at: usize) {
        if *ty == site.own || !ty.is_known() {
            return;
        }
        let line = self.parse.span(at, at).line.to_string();
        let example = format!("{}: {ty} = {}", site.head, site.value);
        let (ty_text, own) = (ty.to_string(), site.own.to_string());
        let d = self
            .diagnostic(
                Code::WidenedLocal,
                site.start,
                site.end,
                &[
                    ("name", &site.name),
                    ("ty", &ty_text),
                    ("own", &own),
                    ("cause", cause),
                    ("line", &line),
                    ("example", &example),
                ],
            )
            .with_fix(self.parse.span(site.end, site.end), "", format!(": {ty}"))
            .expect("W-WIDENED-LOCAL is fixable");
        self.place_widening(site, d);
    }

    /// Puts `d`, a diagnostic at `site`'s declaration, where the warning it
    /// drew stands, or after the others when it drew none, and marks it.
    pub(crate) fn place_widening(&mut self, site: &DeclSite, d: Diagnostic) {
        let earlier = site.warned.get().filter(|&i| {
            self.out
                .diags
                .get(i)
                .is_some_and(|w| w.code == Code::WidenedLocal && w.primary == d.primary)
        });
        match earlier {
            Some(i) => self.out.diags[i] = d,
            None => {
                site.warned.set(Some(self.out.diags.len()));
                self.out.diags.push(d);
            }
        }
    }
}
