//! D-NEVER-NONE (rulings ▸ Forty-eighth round 23 and 26): testing or
//! unwrapping a value already known to exist. The subject is a local or a
//! parameter, named (`b != none`, `b == none`, `let s = b`, `let s = b
//! else`) or unwrapped (`let b`), whose type is a reference that is not
//! optional, or which the flow walk has narrowed on every path reaching
//! here. A wait, an assignment that may make it none and a loop's top end
//! a narrowing (optional_flow.rs), so a test there is legal; a field or a
//! top-level `var` is narrowed only within one statement and never judged
//! here. A `match` on such a name with a `none =>` arm is judged at the
//! arm's pattern (question 311).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{BinExpr, Expr, Node};

use super::{Key, Narrowed, Walk};
use crate::optional_conds::none_test;
use crate::program::{NodeKey, Resolution};
use crate::tile_handles::label;
use crate::ty::Ty;

/// What a refused test or unwrap is: its text and what it then always does.
pub(crate) enum Form<'s> {
    /// `s != none` (true) or `s == none`.
    Test(bool),
    /// `let b`.
    Unwrap,
    /// `let p = s`: the binder's text.
    Bind(&'s str),
    /// `let p = s else { … }`: the binder's text.
    LetElse(&'s str),
    /// A `none =>` arm of `match s`.
    NoneArm,
}

impl<'a> Walk<'_, 'a> {
    /// Why the subject typed at `typed`, the local `key`, cannot be none
    /// here; None where it may be, or where no path reaches.
    fn never_none(&self, typed: Node<'a>, key: Key<'a>, narrowed: &Narrowed<'a>) -> Option<String> {
        if self.state.is_none() || !matches!(key, Key::Local(_)) {
            return None;
        }
        let at = NodeKey::of(self.file, typed);
        match self.program.expr_types.get(&at) {
            // Held across a wait that can kill it, it may be gone: that is
            // D-REF-ACROSS-WAIT's to say, with the opposite remedy (review
            // rv26 F5).
            Some(Ty::Kind(_) | Ty::Protocol(_))
                if self.program.effects.stale_refs.contains(&at) =>
            {
                None
            }
            Some(t @ (Ty::Kind(_) | Ty::Protocol(_))) => Some(format!("its type is {t}")),
            Some(Ty::Optional(_)) if self.is_narrowed(key, narrowed) => {
                Some("already checked".into())
            }
            _ => None,
        }
    }

    /// `s != none` or `s == none` at `n`, on a name known to exist.
    #[inline(never)]
    pub(super) fn none_test(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let Some((s, ne)) = none_test(BinExpr(n)) else {
            return;
        };
        let s = match s {
            Expr::Paren(p) => match p.inner() {
                Some(i) => i,
                None => return,
            },
            s => s,
        };
        if let Expr::Name(_) = s {
            self.judge_subject(n, s, Form::Test(ne), narrowed);
        }
    }

    /// The value `v` of `let p = v` (a clause, an `if let` or a `let …
    /// else`) at `at`, when it is a name known to exist.
    pub(super) fn judge_value(&mut self, at: Node<'a>, v: Option<Expr<'a>>, form: Form<'_>) {
        if let Some(v @ Expr::Name(_)) = v {
            self.judge_subject(at, v, form, &[]);
        }
    }

    fn judge_subject(
        &mut self,
        at: Node<'a>,
        s: Expr<'a>,
        form: Form<'_>,
        narrowed: &Narrowed<'a>,
    ) {
        let Some(key) = self.key_of(s) else { return };
        if let Some(why) = self.never_none(s.syntax(), key, narrowed) {
            let name = s.syntax().text().trim();
            self.refuse(at, name, &why, form);
        }
    }

    /// A `none =>` arm, pattern `p`, of a `match` on `s`, when `s` is a
    /// name known to exist (question 311).
    pub(super) fn judge_none_arm(&mut self, p: Node<'a>, s: Expr<'a>) {
        if let Expr::Name(_) = s {
            self.judge_subject(p, s, Form::NoneArm, &[]);
        }
    }

    /// `let b` at clause `u` whose subject is `key`, when `b` is known to
    /// exist.
    pub(super) fn judge_unwrap(&mut self, u: Node<'a>, name: &'a str, key: Key<'a>) {
        let local = matches!(
            self.program.resolutions.get(&NodeKey::of(self.file, u)),
            Some(Resolution::Local | Resolution::Param)
        );
        if local && let Some(why) = self.never_none(u, key, &[]) {
            self.refuse(u, name, &why, Form::Unwrap);
        }
    }

    fn refuse(&mut self, at: Node<'a>, s: &str, why: &str, form: Form<'_>) {
        let (test, outcome, action) = wording(&form, s, true);
        let (start, end) = at.range();
        let span = self.program.files[self.file].span(start, end);
        let d = Diagnostic::from_catalog(
            Code::NeverNone,
            span,
            &[
                ("subject", s),
                ("why", why),
                ("test", &test),
                ("outcome", outcome),
                ("action", &action),
            ],
        )
        .expect("08's template, filled with its holes")
        .with_item(label(&self.item, start));
        self.out.push(d);
    }
}

/// D-NEVER-NONE's `test`, `outcome` and `action` for `form` on subject
/// `s`. `reference`: `s` is a reference known to exist; otherwise a value
/// of a type that has no none at all, such as `5` (rulings ▸ Forty-ninth
/// round 25), which no wording should call "known to exist".
pub(crate) fn wording(form: &Form<'_>, s: &str, reference: bool) -> (String, &'static str, String) {
    match form {
        Form::Test(true) => (
            format!("{s} != none"),
            "is always true",
            format!("drop the test; {s} is already known to exist"),
        ),
        Form::Test(false) => (
            format!("{s} == none"),
            "is always false",
            "drop the test and what runs only when it holds".to_owned(),
        ),
        Form::Unwrap if reference => (
            format!("let {s}"),
            "always holds",
            format!("drop let {s}; {s} is already known to exist"),
        ),
        Form::Unwrap => (
            format!("let {s}"),
            "always holds",
            format!("drop let {s}; {s} is not an optional"),
        ),
        Form::Bind(p) => (
            format!("let {p} = {s}"),
            "always holds",
            format!("drop let {p} = {s} and write {s} for {p}"),
        ),
        Form::LetElse(p) => (
            format!("let {p} = {s}"),
            "never runs its else",
            format!("drop the else: let {p} = {s}"),
        ),
        Form::NoneArm => (
            "none =>".to_owned(),
            "never matches",
            "drop the none arm".to_owned(),
        ),
    }
}
