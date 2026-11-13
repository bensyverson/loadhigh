//! D-OPTIONAL-UNCHECKED's reason and remedy, as both checkers word them:
//! today's flow walk (optional_judge.rs ▸ diagnostic) and the core-language
//! elaborator (elab/unchecked.rs, elab/stmt_leaves.rs). Split from
//! optional_judge.rs, which finds the accesses.

use ldh_diag::Code;

use crate::optional_judge::{Does, Through, shown};

/// Why an access may be none.
pub(crate) enum Why {
    /// No `let` unwraps it: its type (`its type is Ball?`) or the spawn
    /// that bound it; and, where it follows an early exit on `== none`,
    /// that exit's block (`{ return }`), so the remedy offers `guard let`
    /// (rulings ▸ Seventy-sixth round 1; early_exit.rs).
    Unnarrowed {
        spawned: Option<String>,
        early: Option<String>,
    },
    /// An unwrapping that held before the wait (its text and line) ended
    /// there (rulings ▸ Forty-seventh round 14).
    Waited(String, usize),
}

/// What D-OPTIONAL-UNCHECKED says of an access, whichever checker found
/// it: what it reaches through, the optional's type as shown (`Ball?`),
/// the initial a remedy's binder starts from (the kind's, or `a`), what
/// the access does, and the item's text, in which a binder must be fresh.
pub(crate) struct Wording<'s> {
    pub through: Through<'s>,
    pub ty: String,
    pub initial: String,
    pub does: Does<'s>,
    pub scope: &'s str,
}

/// The reason and remedy D-OPTIONAL-UNCHECKED gives for `w`, `why` it may
/// be none. Shared with the elaborator (elab/unchecked.rs), so the two
/// word one access alike.
pub(crate) fn reason_and_remedy(w: &Wording<'_>, why: &Why) -> (String, Option<String>) {
    let name = shown(w.through);
    match (why, w.through) {
        (Why::Waited(wait, line), _) => (
            format!("checked before {wait} (:{line})"),
            Some(format!(
                "check it again after the wait: if let {name} {{ … }}, or guard let {name} else {{ … }}"
            )),
        ),
        (Why::Unnarrowed { .. }, Through::Field(_)) => (
            format!("its type is {}", w.ty),
            Some(format!(
                "bind it to a local first, since anything may write a field between statements: if let {} = {name} {{ … }}",
                new_name(w.through, w.scope)
            )),
        ),
        (
            Why::Unnarrowed {
                spawned: Some(s),
                early,
            },
            _,
        ) => (s.clone(), spawned_remedy(name, w, early.as_deref())),
        (
            Why::Unnarrowed {
                spawned: None,
                early,
            },
            _,
        ) => (
            format!("its type is {}", w.ty),
            Some(unspawned_remedy(name, w, early.as_deref())),
        ),
    }
}

/// A name to bind other than `name`'s own last word (rulings ▸
/// Forty-seventh round 7: `if let b = b` is D-SHADOWS-LOCAL): `s` for a
/// local, `t` for a field (`if let t = self.target`), the other where the
/// name is already that; numbered where `scope` names it ([`fresh`]).
fn new_name(t: Through<'_>, scope: &str) -> String {
    let wanted = match t {
        Through::Local("s") => "t",
        Through::Local(_) => "s",
        Through::Field(path) if path.rsplit('.').next() == Some("t") => "s",
        Through::Field(_) => "t",
        Through::Subscript(_) => "s",
    };
    fresh(scope, wanted)
}

/// The remedy where no spawn bound `name` (a parameter, a declared
/// `Ball?`, a pool's subscript): unwrap it, under its own name where it is
/// a local (rulings ▸ Forty-eighth round 22; `if let b` is no shadow,
/// Forty-seventh round 8), by `guard let` where the access follows an
/// early exit on `== none` (its block `early`; rulings ▸ Seventy-sixth
/// round 1), and the chain form of access `w` (the optional-chaining design
/// ▸ P10): a write chained first, a read's default after the unwrapping.
/// Never an automatic fix: `?.` turns "refused" into "skipped", which is
/// the writer's choice.
fn unspawned_remedy(name: &str, w: &Wording<'_>, early: Option<&str>) -> String {
    let binder = || fresh(w.scope, &w.initial);
    let unwrap = match (w.through, w.does, early) {
        (Through::Subscript(s), Does::Kill, _) => return kill_remedy(s, &binder()),
        (Through::Subscript(s), _, _) => format!("if let {} = {s} {{ … }}", binder()),
        (_, _, Some(exit)) => format!("guard let {name} else {exit}"),
        _ => format!("if let {name} {{ … }}"),
    };
    match (w.does, chained(name, w.does)) {
        (Does::Write(_), Some(chain)) => {
            format!("chain it, skipped when none: {chain}, or unwrap it: {unwrap}")
        }
        (Does::Read { .. }, Some(chain)) => {
            format!("unwrap it: {unwrap}, or give a default: {chain}")
        }
        _ if matches!(w.through, Through::Subscript(_)) => format!("unwrap it: {unwrap}"),
        _ if early.is_some() => format!("unwrap it: {unwrap}, or if let {name} {{ … }}"),
        _ => format!("unwrap it: if let {name} {{ … }}, or guard let {name} else {{ … }}"),
    }
}

/// The remedy where a spawn bound `name`: the row's, or after an early
/// exit on `== none` (its block `early`) the row's with `guard let` first,
/// then the chain form of access `w`, when it has one.
fn spawned_remedy(name: &str, w: &Wording<'_>, early: Option<&str>) -> Option<String> {
    let row = match early {
        Some(exit) => {
            format!("unwrap it: guard let {name} else {exit}, or use spawn … else {{ }}")
        }
        None => Code::OptionalUnchecked
            .remedy_template()
            .replace("{name}", name),
    };
    let Some(chain) = chained(name, w.does) else {
        return early.is_some().then_some(row);
    };
    Some(match w.does {
        Does::Write(_) => format!("{row}, or chain it, skipped when none: {chain}"),
        _ => format!("{row}, or give a default: {chain}"),
    })
}

/// What access `does` writes through a chain from `name`: the write with
/// `?.` for its first `.` (`b?.hp = 1`), or the read with its default
/// (`b?.hp ?? 0`); None where it has no such form.
fn chained(name: &str, does: Does<'_>) -> Option<String> {
    match does {
        Does::Write(line) => {
            let rest = line.get(name.len()..)?;
            rest.starts_with('.').then(|| format!("{name}?{rest}"))
        }
        Does::Read { field, default } => Some(format!("{name}?.{field} ?? {}", default?)),
        Does::Other | Does::Kill => None,
    }
}

/// `wanted`, or `wanted` with the first of 2, 3, … after it, whichever no
/// word of `scope` (the enclosing item's text) is, so a remedy's binder,
/// followed, shadows no parameter, local or field (review rv64b F8: `if
/// let b = b.mate?.mate { kill b }` was D-SHADOWS-LOCAL). Every word
/// counts, a field's or a comment's too: a name used nowhere in the item
/// is free in it. Shared with the elaborator (elab/stmt_leaves.rs).
pub(crate) fn fresh(scope: &str, wanted: &str) -> String {
    let taken: std::collections::HashSet<&str> = scope
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .collect();
    if !taken.contains(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|i| format!("{wanted}{i}"))
        .find(|n| !taken.contains(n.as_str()))
        .expect("a scope's words are finite")
}

/// The source of the top-level item of `p` around byte `at`, the scope a
/// remedy's binder must be fresh in ([`fresh`]); empty where none is.
pub(crate) fn item_scope(p: &ldh_syntax::Parse, at: usize) -> &str {
    p.file()
        .items()
        .map(|i| i.syntax())
        .find(|n| {
            let (Some(a), Some(b)) = (n.first_token(), n.last_token()) else {
                return false;
            };
            (a.start..b.end()).contains(&at)
        })
        .map_or("", |n| n.text(p.source()))
}

/// D-OPTIONAL-UNCHECKED's remedy for `kill shown`, a value no narrowing
/// reaches (a pool's subscript, a chain, a call), binding it to `b`.
/// Shared with the elaborator (elab/stmt_leaves.rs).
pub(crate) fn kill_remedy(shown: &str, b: &str) -> String {
    format!("unwrap it: if let {b} = {shown} {{ kill {b} }}")
}
