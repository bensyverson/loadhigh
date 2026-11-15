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
/// the access does, and the item's words, which a binder must not be.
pub(crate) struct Wording<'s> {
    pub through: Through<'s>,
    pub ty: String,
    pub initial: String,
    pub does: Does<'s>,
    pub scope: &'s Taken<'s>,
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
/// name is already that; numbered where `scope` names it ([`Taken::fresh`]).
fn new_name(t: Through<'_>, scope: &Taken<'_>) -> String {
    let wanted = match t {
        Through::Local("s") => "t",
        Through::Local(_) => "s",
        Through::Field(path) if path.rsplit('.').next() == Some("t") => "s",
        Through::Field(_) => "t",
        Through::Subscript(_) => "s",
    };
    scope.fresh(wanted)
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
    let binder = || w.scope.fresh(&w.initial);
    let unwrap = match (w.through, w.does, early) {
        (Through::Subscript(s), Does::Kill, _) => return kill_remedy(s, &binder()),
        (Through::Subscript(s), _, _) => format!("if let {} = {s} {{ … }}", binder()),
        // `hurt(c)`: `if let c { hurt(c) }` (rulings ▸ Seventy-eighth
        // round 2).
        (_, Does::Pass(Some(line)), Some(exit)) => {
            return format!(
                "unwrap it: guard let {name} else {exit}, or if let {name} {{ {line} }}"
            );
        }
        (_, Does::Pass(Some(line)), None) => {
            return format!("unwrap it: if let {name} {{ {line} }}");
        }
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
        Does::Other | Does::Kill | Does::Pass(_) => None,
    }
}

/// The words of one item's text (the scope a remedy's binder must be
/// fresh in), split once, when the first remedy asks, so an item with N
/// remedies costs its text once and not N times (review rv66b Q1: one
/// `proc` of 4000 field remedies took 111 s). Every word counts, a
/// field's or a comment's too: a name used nowhere in the item is free in
/// it. Shared with the elaborator, which keeps one per item
/// (elab/unchecked.rs ▸ taken).
pub(crate) struct Taken<'s> {
    scope: &'s str,
    // Owned, so a `Taken` borrowed briefly lends as a shorter-lived one.
    words: std::cell::OnceCell<std::collections::HashSet<Box<str>>>,
}

impl<'s> Taken<'s> {
    pub(crate) fn new(scope: &'s str) -> Self {
        Taken {
            scope,
            words: std::cell::OnceCell::new(),
        }
    }

    fn contains(&self, w: &str) -> bool {
        self.words
            .get_or_init(|| {
                self.scope
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .map(Box::from)
                    .collect()
            })
            .contains(w)
    }

    /// `wanted`, or `wanted` with the first of 2, 3, … after it, whichever
    /// no word of the item is, so a remedy's binder, followed, shadows no
    /// parameter, local or field (review rv64b F8: `if let b = b.mate?.mate
    /// { kill b }` was D-SHADOWS-LOCAL).
    pub(crate) fn fresh(&self, wanted: &str) -> String {
        self.fresh_where(wanted, |_| true)
    }

    /// [`Self::fresh`], skipping too each name `free` refuses: one the
    /// item's text need not hold, such as a global or a field of the
    /// scene a test runs in (review rv98 F1).
    pub(crate) fn fresh_where(&self, wanted: &str, free: impl Fn(&str) -> bool) -> String {
        let ok = |n: &str| !self.contains(n) && free(n);
        if ok(wanted) {
            return wanted.to_owned();
        }
        (2..)
            .map(|i| format!("{wanted}{i}"))
            .find(|n| ok(n))
            .expect("a program's names are finite")
    }
}

/// The token range of the top-level item of `p` around byte `at`, and its
/// source; an empty range and text where none is.
fn item_at(p: &ldh_syntax::Parse, at: usize) -> ((usize, usize), &str) {
    p.file()
        .items()
        .map(|i| i.syntax())
        .find_map(|n| {
            let (a, b) = (n.first_token()?, n.last_token()?);
            let range = (a.start, b.end());
            (range.0..range.1)
                .contains(&at)
                .then(|| (range, n.text(p.source())))
        })
        .unwrap_or(((at, at), ""))
}

/// The words of the item a checker reports in last, kept while its
/// reports stay in that item, so each item's text is split once however
/// many remedies it gets ([`Taken`]; review rv66b Q1).
#[derive(Default)]
pub(crate) struct ItemWords<'s> {
    last: Option<((usize, usize, usize), Taken<'s>)>,
}

impl<'s> ItemWords<'s> {
    /// The words of the item of `p` (file `file`) around byte `at`.
    pub(crate) fn at(&mut self, p: &'s ldh_syntax::Parse, file: usize, at: usize) -> &Taken<'s> {
        let hit =
            matches!(&self.last, Some(((f, a, b), _)) if *f == file && (*a..*b).contains(&at));
        if !hit {
            let ((a, b), text) = item_at(p, at);
            self.last = Some(((file, a, b), Taken::new(text)));
        }
        &self.last.as_ref().expect("set above").1
    }
}

/// D-OPTIONAL-UNCHECKED's remedy for `kill shown`, a value no narrowing
/// reaches (a pool's subscript, a chain, a call), binding it to `b`.
/// Shared with the elaborator (elab/stmt_leaves.rs).
pub(crate) fn kill_remedy(shown: &str, b: &str) -> String {
    format!("unwrap it: if let {b} = {shown} {{ kill {b} }}")
}

/// The name the remedy binds in place of `name`, an unwrapped name
/// assigned (rulings ▸ Seventy-eighth round 1): `t`, or `s` where `name`
/// is `t`, as D-UNWRAP-NOT-LOCAL's remedy names it (conditions.rs).
pub(crate) fn rebind_name(name: &str) -> &'static str {
    if name == "t" { "s" } else { "t" }
}

/// D-LET-REASSIGNED's remedy where `name` is a name `if let` (or, with
/// `guard`, `guard let`) unwrapped, which is a `let` (rulings ▸
/// Seventy-eighth round 1): assign it where it is not unwrapped, or bind
/// the optional to a new name, `binder`, fresh in the item. Shared with the
/// elaborator (elab/place_base.rs), so the two word it alike.
pub(crate) fn unwrapped_reassigned(name: &str, guard: bool, binder: &str) -> String {
    if guard {
        format!(
            "assign {name} before the guard, or bind a new name: guard let {binder} = {name} else {{ … }}"
        )
    } else {
        format!(
            "assign {name} outside the block, or bind a new name: if let {binder} = {name} {{ … }}"
        )
    }
}

/// Whether the `let NAME` clause naming its name at byte `at` of `p` is a
/// `guard let`'s, not an `if let`'s: the innermost `if` or `guard` around
/// it. By a loop down the item's tree.
pub(crate) fn unwrapped_by_guard(p: &ldh_syntax::Parse, at: usize) -> bool {
    use ldh_syntax::NodeKind;
    let Some(item) = p
        .file()
        .items()
        .map(|i| ldh_syntax::ast::Node::new(i.syntax(), i.source_text()))
        .find(|n| n.range().0 <= at && at < n.range().1)
    else {
        return false;
    };
    let mut guard = false;
    let mut cur = item;
    while let Some(c) = cur.children().find(|c| {
        let (s, e) = c.range();
        s <= at && at < e
    }) {
        match c.kind() {
            NodeKind::GuardStmt => guard = true,
            NodeKind::IfStmt | NodeKind::IfLet => guard = false,
            _ => {}
        }
        cur = c;
    }
    guard
}

/// The statement written on the line around byte `at` of `source`, where
/// `if let c { … }` may wrap it whole: one with no block and no
/// declaration (a `let` inside the `if let` would end with it), whole on
/// its line: its brackets balance and the line before does not leave one
/// open or end mid-expression (`hurt(\n  c\n)`, whose line `c` is no
/// statement: review rv67a F10).
pub(crate) fn passed_line(source: &str, at: usize) -> Option<&str> {
    let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = source[at..].find('\n').map_or(source.len(), |i| at + i);
    let line = source[start..end].split("//").next()?.trim();
    let plain = !line.contains(['{', '}', ';'])
        && !["let ", "var ", "if ", "while ", "for ", "match ", "guard "]
            .iter()
            .any(|k| line.starts_with(k));
    (plain && balanced(line) && !continued(&source[..start])).then_some(line)
}

/// Whether `line`'s parentheses and brackets close in order.
fn balanced(line: &str) -> bool {
    let mut depth = 0i32;
    for c in line.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// Whether the last line written in `before` (comments and blank lines
/// aside) runs on into the next: it ends with an opening bracket, a comma
/// or an operator.
fn continued(before: &str) -> bool {
    let last = before
        .lines()
        .rev()
        .map(|l| l.split("//").next().unwrap_or(l).trim_end())
        .find(|l| !l.trim().is_empty());
    last.and_then(|l| l.chars().last()).is_some_and(|c| {
        matches!(
            c,
            '(' | '[' | ',' | '=' | '+' | '-' | '*' | '/' | '%' | '&' | '|' | '^' | '<' | '>' | '.'
        )
    })
}
