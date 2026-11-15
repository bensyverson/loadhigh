//! D-NEVER-NONE (rulings ▸ Forty-eighth round 23 and 26): testing or
//! unwrapping a value already known to exist. The subject is a local or a
//! parameter, named (`b != none`, `b == none`, `let s = b`, `let s = b
//! else`) or unwrapped (`let b`), whose type is a reference that is not
//! optional, or which a `let b` clause has unwrapped on every path reaching
//! here (no test narrows: rulings ▸ Seventy-sixth round 1). A wait, an
//! assignment and a loop's top end an unwrapping (optional_flow.rs), so a
//! test there is legal; a field or a top-level `var` is never judged here.
//! A `match` on such a name with a `none =>` arm is judged at the arm's
//! pattern (question 311).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{BinExpr, CoalesceExpr, Expr, Node, OptFieldExpr, Place, PlaceSeg};

use super::{Key, Walk};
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
    /// `let p = s` of a set of actors, a pool or a protocol, which has no
    /// fields to write `s` for `p` in (rulings ▸ Eighty-sixth round 4):
    /// the binder's text.
    Each(&'s str),
    /// `let s` of a set of actors, which leaves no condition once dropped:
    /// the binder a `for` over it takes ([`each_binder`]).
    EachName(&'s str),
    /// `let p = s else { … }`: the binder's text.
    LetElse(&'s str),
    /// A `none =>` arm of `match s`.
    NoneArm,
}

impl<'a> Walk<'_, 'a> {
    /// Why the subject typed at `typed`, the local `key`, cannot be none
    /// here; None where it may be, or where no path reaches.
    fn never_none(&self, typed: Node<'a>, key: Key<'a>) -> Option<String> {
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
            Some(Ty::Optional(_)) if self.is_narrowed(key) => Some("already checked".into()),
            _ => None,
        }
    }

    /// `s != none` or `s == none` at `n`, on a name known to exist.
    #[inline(never)]
    pub(super) fn none_test(&mut self, n: Node<'a>) {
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
            self.judge_subject(n, s, Form::Test(ne));
        }
    }

    /// The value `v` of `let p = v` (a clause, an `if let` or a `let …
    /// else`) at `at`, when it is a name known to exist.
    pub(super) fn judge_value(&mut self, at: Node<'a>, v: Option<Expr<'a>>, form: Form<'_>) {
        if let Some(v @ Expr::Name(_)) = v {
            self.judge_subject(at, v, form);
        }
    }

    fn judge_subject(&mut self, at: Node<'a>, s: Expr<'a>, form: Form<'_>) {
        let Some(key) = self.key_of(s) else { return };
        if let Some(why) = self.never_none(s.syntax(), key) {
            let name = s.syntax().text().trim();
            self.refuse(at, name, &why, form);
        }
    }

    /// A `none =>` arm, pattern `p`, of a `match` on `s`: D-NEVER-NONE when
    /// `s` is a name known to exist (question 311). A name a `let` clause
    /// unwrapped in a scope open here, whose unwrapping a wait ended, is
    /// optional again, and a `none =>` arm on an optional is refused
    /// (rulings ▸ Sixty-first round 1): the elaborator types the name as
    /// the plain reference there, so that refusal is this walk's, worded
    /// as the elaborator's on a plain optional (elab/patterns.rs ▸
    /// keyword_pattern; leaf `UASDw9`).
    pub(super) fn judge_none_arm(&mut self, p: Node<'a>, s: Expr<'a>) {
        let Expr::Name(_) = s else { return };
        let Some(key) = self.key_of(s) else { return };
        if self.never_none(s.syntax(), key).is_some() {
            self.judge_subject(p, s, Form::NoneArm);
            return;
        }
        let typed = self
            .program
            .expr_types
            .get(&NodeKey::of(self.file, s.syntax()));
        if let Some(Ty::Optional(inner)) = typed
            && self.state.is_some()
            && self.is_unwrapped_let(key)
        {
            let (start, end) = p.range();
            let want = inner.to_string();
            let place = crate::pattern_rules::pattern_place("match");
            let d = Diagnostic::from_catalog(
                Code::TypeMismatch,
                self.program.files[self.file].span(start, end),
                &[
                    ("want", &want),
                    ("place", &place),
                    ("got", "none"),
                    ("expr", "none"),
                ],
            )
            .expect("08's template, filled with its holes")
            .with_item(label(&self.item, start));
            self.out.push(d);
        }
    }

    /// `let b` at clause `u` whose subject is `key`, when `b` is known to
    /// exist.
    pub(super) fn judge_unwrap(&mut self, u: Node<'a>, name: &'a str, key: Key<'a>) {
        let local = matches!(
            self.program.resolutions.get(&NodeKey::of(self.file, u)),
            Some(Resolution::Local | Resolution::Param)
        );
        if local && let Some(why) = self.never_none(u, key) {
            self.refuse(u, name, &why, Form::Unwrap);
        }
    }

    /// Whether `e` is a local or parameter of an optional type that the
    /// flow walk narrowed on every path to here.
    fn narrowed_optional(&self, e: Expr<'a>) -> bool {
        let typed = self
            .program
            .expr_types
            .get(&NodeKey::of(self.file, e.syntax()));
        self.state.is_some()
            && matches!(typed, Some(Ty::Optional(_)))
            && self
                .key_of(e)
                .is_some_and(|k| matches!(k, Key::Local(_)) && self.is_narrowed(k))
    }

    /// `b?.vx` at `n`, on a name narrowed on every path here: D-NEVER-NONE
    /// at the `?.`, fixed by writing `.` (the optional-chaining design ▸
    /// P5). A base that cannot be none by its type is the checker's.
    #[inline(never)]
    pub(super) fn opt_link(&mut self, n: Node<'a>) {
        let f = OptFieldExpr(n);
        let (Some(base @ Expr::Name(_)), Some(name)) = (f.base(), f.name()) else {
            return;
        };
        let Some(dot) = n.tokens().find(|t| t.kind == TokenKind::QuestionDot) else {
            return;
        };
        if self.narrowed_optional(base) {
            let subject = base.syntax().text().trim();
            let fixed = format!("{subject}.{}", name.text);
            self.never_skips(dot.start, subject, &fixed);
        }
    }

    /// `b?.vx = 1`, place `p`, on a name narrowed on every path here, as
    /// [`Self::opt_link`] judges a read.
    #[inline(never)]
    pub(super) fn place_link(&mut self, p: Place<'a>) {
        let (Some(base), Some(PlaceSeg::OptField(name))) =
            (p.base(), p.segments().first().copied())
        else {
            return;
        };
        let k = NodeKey::of(self.file, p.0);
        let local = matches!(
            self.program.resolutions.get(&k),
            Some(Resolution::Local | Resolution::Param)
        );
        let key = Key::Local(self.decl(base.text));
        let optional = matches!(self.program.expr_types.get(&k), Some(Ty::Optional(_)));
        if !(local && optional && self.state.is_some() && self.is_narrowed(key)) {
            return;
        }
        let before = &p.0.source[..name.token.start];
        if let Some(at) = before.rfind("?.") {
            let fixed = format!("{}.{}", base.text, name.text);
            self.never_skips(at, base.text, &fixed);
        }
    }

    /// D-NEVER-NONE at the `?.` starting at byte `at`, `subject` narrowed.
    fn never_skips(&mut self, at: usize, subject: &str, fixed: &str) {
        let file = &self.program.files[self.file];
        let action = format!("write {fixed}");
        let d = Diagnostic::from_catalog(
            Code::NeverNone,
            file.span(at, at + 2),
            &[
                ("subject", subject),
                ("why", "already checked"),
                ("test", "?."),
                ("outcome", "never skips"),
                ("action", &action),
            ],
        )
        .expect("08's template, filled with its holes")
        .with_item(label(&self.item, at));
        let d =
            crate::optional_chain::link_fix(d, file.source(), at, at + 2, |s, e| file.span(s, e));
        self.out.push(d);
    }

    /// `a ?? d` at `n` whose `a` cannot be none here: a narrowed name, or a
    /// chain whose one `?.` is on one (the fix of that `?.` leaves this
    /// `??` unused, so the two are reported together, design ▸ P5).
    #[inline(never)]
    pub(super) fn default_unused(&mut self, n: Node<'a>) {
        let c = CoalesceExpr(n);
        let Some(lhs) = c.lhs() else { return };
        let typed = self
            .program
            .expr_types
            .get(&NodeKey::of(self.file, lhs.syntax()));
        if !matches!(typed, Some(Ty::Optional(_))) {
            return;
        }
        let subject = match lhs {
            Expr::Name(_) => lhs,
            _ => match lone_link_base(lhs) {
                Some(b) => b,
                None => return,
            },
        };
        if !self.narrowed_optional(subject) || self.still_optional(lhs) {
            return;
        }
        let file = &self.program.files[self.file];
        let item = &self.item;
        let d = crate::optional_chain::never_used_diagnostic(
            c,
            lhs.syntax().text().trim(),
            "already checked",
            |code, s, e, args| {
                Diagnostic::from_catalog(code, file.span(s, e), args)
                    .expect("08's template, filled with its holes")
                    .with_item(label(item, s))
            },
            |s, e| file.span(s, e),
        );
        if let Some(d) = d {
            self.out.push(d);
        }
    }

    /// Whether `lhs`, a chain whose one `?.` is on a narrowed name, would
    /// still be optional written with `.`: its last member's own type is
    /// (`b?.target` with `target: Foe?` is `b.target`, a `Foe?`), so a `??`
    /// after it is still used (review rv31 F1). A name is not; a call is
    /// taken to be, since a ring's `pop()` is optional.
    fn still_optional(&self, lhs: Expr<'a>) -> bool {
        let recorded = |b: Option<Expr<'a>>| {
            b.and_then(|b| {
                self.program
                    .expr_types
                    .get(&NodeKey::of(self.file, b.syntax()))
            })
        };
        let (base, name) = match lhs {
            Expr::Name(_) => return false,
            Expr::OptField(f) => (recorded(f.base()), f.name()),
            Expr::Field(f) => (recorded(f.base()), f.name()),
            Expr::Index(i) => {
                let e = recorded(i.base()).map(crate::optional_chain::element);
                return matches!(e, Some(Ty::Optional(_)));
            }
            _ => return true,
        };
        let (Some(t), Some(n)) = (base, name) else {
            return true;
        };
        let own = crate::optional_judge::member_ty(self.program, t, n.text);
        matches!(own, Ty::Optional(_))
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

/// Drops the fixes of each D-NEVER-NONE in `out` that edit inside another
/// one's: `b?.hp ?? b?.hp ?? 0` with `b` narrowed is two reports, and the
/// first's fix deletes the second's text (`?? b?.hp ?? 0`), so applied
/// together they would leave the program broken (review rv33 F4; 08 ▸
/// D-MEMBER-TWICE, Revision 51: overlapping edits are a defect). The
/// earlier report keeps its fix, whose edits enclose the later one's; the
/// later report stands, true but with nothing left to fix once the first
/// is applied.
pub(super) fn settle_fixes(out: &mut [Diagnostic]) {
    let mut order: Vec<usize> = (0..out.len())
        .filter(|&i| out[i].code == Code::NeverNone && !out[i].fixes.is_empty())
        .collect();
    order.sort_by_key(|&i| out[i].fixes.iter().map(|e| e.span.start).min());
    let mut kept: Vec<(usize, usize)> = Vec::new();
    for i in order {
        let overlaps = out[i].fixes.iter().any(|e| {
            kept.iter()
                .any(|&(s, t)| e.span.start < t && s < e.span.end.max(e.span.start + 1))
        });
        if overlaps {
            out[i].fixes.clear();
        } else {
            kept.extend(out[i].fixes.iter().map(|e| (e.span.start, e.span.end)));
        }
    }
}

/// The base of the one `?.` link in chain `e`'s postfix sequence, when it
/// has exactly one.
fn lone_link_base(e: Expr<'_>) -> Option<Expr<'_>> {
    let mut e = e;
    let mut found = None;
    loop {
        let next = match e {
            Expr::OptField(f) => {
                if found.is_some() {
                    return None;
                }
                found = f.base();
                f.base()
            }
            Expr::Field(f) => f.base(),
            Expr::Index(i) => i.base(),
            Expr::Call(c) => c.callee(),
            _ => return found,
        };
        match next {
            Some(n) => e = n,
            None => return found,
        }
    }
}

/// The binder a `for` over the set named `s` takes in a remedy: the
/// first letter of its last name, lowercased (`h` for `Hp`, `k` for `ks`).
pub(crate) fn each_binder(s: &str) -> String {
    let last = s.rsplit('.').next().unwrap_or(s);
    match last.chars().next() {
        Some(c) if c.is_ascii_alphabetic() => c.to_ascii_lowercase().to_string(),
        _ => "x".to_owned(),
    }
}

/// Whether `n` is a built-in name or a reserved word, which no binder a
/// remedy offers may take. [`each_binder`]'s letter, numbered or not, is
/// none today; this keeps it so should a one-letter built-in come.
pub(crate) fn builtin_or_reserved(n: &str) -> bool {
    use crate::builtins as b;
    ldh_syntax::is_reserved(n)
        || [
            b::GLOBAL_GUARDED,
            b::OWNER_GUARDED,
            b::ACTOR_FIELDS,
            b::CALLABLES,
            b::TEST_ONLY,
            b::INPUTS,
        ]
        .iter()
        .any(|l| l.contains(&n))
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
        Form::Each(p) => (
            format!("let {p} = {s}"),
            "always holds",
            format!("write for {p} in {s} {{ … }}"),
        ),
        Form::EachName(p) => (
            format!("let {s}"),
            "always holds",
            format!("write for {p} in {s} {{ … }}, and {p} for {s} in its body"),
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

#[cfg(test)]
mod tests {
    use super::builtin_or_reserved;

    #[test]
    fn a_remedys_binder_takes_no_built_in_or_reserved_word() {
        for taken in ["it", "line", "for", "none", "pos", "self", "abs", "held"] {
            assert!(builtin_or_reserved(taken), "{taken}");
        }
        for free in ["k", "k2", "h3", "x"] {
            assert!(!builtin_or_reserved(free), "{free}");
        }
    }
}
