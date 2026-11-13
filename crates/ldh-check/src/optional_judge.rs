//! The accesses D-OPTIONAL-UNCHECKED judges, and its diagnostic
//! (optional_flow.rs walks the flow that decides whether each is
//! narrowed).
//!
//! An access is a field read or written (a write counts as a read)
//! through a value of type `Kind?` or `Protocol?`: a local or parameter
//! (`b.vx`), or a field or top-level `var` of that type (`target.vx`,
//! `self.target.vx`, `hero.vx`). `b.alive` is no access: it is a test.
//! `kill e` of an optional reference is one too (rulings ▸ Seventy-third
//! round 6): killing `none` is refused until `e` is narrowed.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, FieldExpr, Item, Place, PlaceSeg, SpawnExpr};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::tile_handles::label;
use crate::ty::Ty;

/// What an access reaches through.
#[derive(Clone, Copy)]
pub(crate) enum Through<'a> {
    /// A local or parameter, by its name.
    Local(&'a str),
    /// A field or a top-level `var`, by its path as written (`self.target`),
    /// narrowed within one statement only, since anything may write it
    /// between statements.
    Field(&'a str),
    /// A pool's subscript, as written (`bs[0]`), which never narrows
    /// (the optional-chaining design ▸ P4); and a chain or any other value
    /// a kill names (a call, a `??`, an `if`), which no flow narrows either.
    Subscript(&'a str),
}

/// An access to judge: what it reaches through, where that is written
/// (its first byte), and its optional type.
pub(crate) struct Access<'a> {
    pub through: Through<'a>,
    pub at: usize,
    pub ty: Ty,
    /// What the access does, for the chain remedies (design ▸ P10).
    pub does: Does<'a>,
}

/// What an access does with the member it reaches.
#[derive(Clone, Copy)]
pub(crate) enum Does<'a> {
    /// Reads member `field`, which has the default `default` where one
    /// reads naturally.
    Read {
        field: &'a str,
        default: Option<&'static str>,
    },
    /// Writes it, by the assignment written from the access on (`b.hp =
    /// 1`).
    Write(&'a str),
    /// Anything else (`&b.hp` lent to an `inout`).
    Other,
    /// Kills the reference itself (`kill c`; rulings ▸ Seventy-third
    /// round 6).
    Kill,
}

/// The default a remedy offers for a member of type `t`.
fn default_of(t: &Ty) -> Option<&'static str> {
    match t.numeric() {
        Ty::Int(_) | Ty::Fx | Ty::Px => Some("0"),
        Ty::Bool => Some("false"),
        Ty::V2 | Ty::Vel2 => Some("(0, 0)"),
        _ => None,
    }
}

/// The type of member `name` of the actor reference `ty` (optional or not).
pub(crate) fn member_ty(program: &CheckedProgram<'_>, ty: &Ty, name: &str) -> Ty {
    let found = match crate::optional_chain::present(ty) {
        Ty::Kind(k) => program
            .symbols
            .kinds
            .get(k.as_str())
            .and_then(|s| s.fields.iter().find(|f| f.name == name))
            .map(|f| f.ty.clone()),
        Ty::Protocol(p) => program
            .symbols
            .protocols
            .get(p.as_str())
            .and_then(|fs| fs.iter().find(|f| f.name == name))
            .map(|f| f.ty.clone()),
        _ => None,
    };
    found
        .or_else(|| crate::builtins::actor_field(name))
        .unwrap_or(Ty::Unknown)
}

/// The assignment written from byte `start` of `source`, when the place
/// ending at byte `end` is its target: to the end of the line, short of a
/// comment.
fn assignment(source: &str, start: usize, end: usize) -> Option<&str> {
    let line_end = source[end..].find('\n').map_or(source.len(), |i| end + i);
    let line = &source[start..line_end];
    let line = line.split("//").next().unwrap_or(line).trim_end();
    let rest = source.get(end..start + line.len())?.trim_start();
    let op_len = rest.find('=')?;
    let assigns = rest[..op_len]
        .chars()
        .all(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '&' | '|' | '^' | '<' | '>'))
        && !rest[op_len + 1..].starts_with('=');
    assigns.then_some(line)
}

fn optional_ref(ty: Option<&Ty>) -> Option<Ty> {
    match ty {
        Some(t @ Ty::Optional(inner)) if inner.is_actor_ref() => Some(t.clone()),
        _ => None,
    }
}

fn holds_field(r: Option<&Resolution>) -> bool {
    matches!(
        r,
        Some(Resolution::OwnerField | Resolution::ActorField | Resolution::Item(Def::Var))
    )
}

/// The access `b.f` is, when it is one.
pub(crate) fn of_field_expr<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    f: FieldExpr<'a>,
) -> Option<Access<'a>> {
    if f.name()?.text == "alive" {
        return None;
    }
    let base = f.base()?;
    // A link mid-chain is the checker's to judge, by its member's own
    // type, not the chain's (optional_chain.rs ▸ chain_member; review rv31
    // F6).
    if crate::optional_chain::in_chain(base) {
        return None;
    }
    let n = base.syntax();
    let k = NodeKey::of(file, n);
    let ty = optional_ref(program.expr_types.get(&k))?;
    let at = n.range().0;
    let field = f.name()?.text;
    let does = Does::Read {
        field,
        default: default_of(&member_ty(program, &ty, field)),
    };
    // `(c).hp` reads through what `c` is; `(b?.target).hp` and
    // `(bs[0]).hp` through what never narrows (review rv31 F7).
    let mut inner = base;
    while let Expr::Paren(p) = inner {
        inner = p.inner()?;
    }
    let (through, at) = match inner {
        Expr::Name(name) => {
            let text = name.name()?.text;
            let k = NodeKey::of(file, inner.syntax());
            let through = match program.resolutions.get(&k) {
                Some(Resolution::Local | Resolution::Param) => Through::Local(text),
                r if holds_field(r) => Through::Field(text),
                _ => return None,
            };
            (through, inner.syntax().range().0)
        }
        _ if crate::optional_chain::in_chain(inner) => (Through::Subscript(n.text().trim()), at),
        Expr::Field(_) => (Through::Field(n.text().trim()), at),
        Expr::Index(_) => (Through::Subscript(n.text().trim()), at),
        _ => return None,
    };
    Some(Access {
        through,
        at,
        ty,
        does,
    })
}

/// The access `kill e` makes, when `e` is an optional reference (rulings
/// ▸ Seventy-third round 6, question 392 (a)): a local or parameter, a
/// field or top-level `var`, or any other value, which never narrows: a
/// pool's subscript, a chain ending in a reference, a call (`keep.top()`,
/// `pick()`), a `??` with an optional default, an `if` (review rv64b F2:
/// these were accepted). `kill (c)` kills what `c` is.
pub(crate) fn of_kill<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    e: Expr<'a>,
) -> Option<Access<'a>> {
    let ty = optional_ref(program.expr_types.get(&NodeKey::of(file, e.syntax())))?;
    let mut inner = e;
    while let Expr::Paren(p) = inner {
        inner = p.inner()?;
    }
    let n = inner.syntax();
    let text = n.text().trim();
    let through = match inner {
        Expr::Name(name) => {
            let text = name.name()?.text;
            match program.resolutions.get(&NodeKey::of(file, n)) {
                Some(Resolution::Local | Resolution::Param) => Through::Local(text),
                r if holds_field(r) => Through::Field(text),
                _ => return None,
            }
        }
        _ if crate::optional_chain::in_chain(inner) => Through::Subscript(text),
        Expr::Field(_) => Through::Field(text),
        _ => Through::Subscript(text),
    };
    Some(Access {
        through,
        at: n.range().0 + (n.text().len() - n.text().trim_start().len()),
        ty,
        does: Does::Kill,
    })
}

/// The access a place `b.f = …` (or `self.target.f = …`) makes, when it
/// makes one: the first segment that reaches a field through an optional.
pub(crate) fn of_place<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    p: Place<'a>,
) -> Option<Access<'a>> {
    let base = p.base()?;
    let segs = p.segments();
    let k = NodeKey::of(file, p.0);
    let res = program.resolutions.get(&k);
    let start = p.0.range().0;
    let field = |i: usize| matches!(segs.get(i), Some(PlaceSeg::Field(f)) if f.text != "alive");
    let does = match assignment(p.0.source, start, p.0.range().1) {
        Some(line) => Does::Write(line),
        None => Does::Other,
    };
    // A place's type entry is its base's (write.rs ▸ place).
    let mut ty = program.expr_types.get(&k).cloned()?;
    // `bs[0].hp = 1`: through a pool's subscript, which never narrows.
    if let (Some(Resolution::Item(Def::Pool)), Some(PlaceSeg::Index(ix))) = (res, segs.first())
        && field(1)
    {
        let after = ix.syntax().range().1;
        let close = p.0.source[after..].find(']').map(|i| after + i + 1)?;
        return Some(Access {
            through: Through::Subscript(&p.0.source[start..close]),
            at: start,
            ty: crate::optional_chain::element(&ty),
            does,
        });
    }
    if let Some(t) = optional_ref(Some(&ty)) {
        if !field(0) {
            return None;
        }
        let through = match res {
            Some(Resolution::Local | Resolution::Param) => Through::Local(base.text),
            r if holds_field(r) => Through::Field(base.text),
            _ => return None,
        };
        return Some(Access {
            through,
            at: start,
            ty: t,
            does,
        });
    }
    // Through a kind's fields: `self.target.vx`.
    for (i, seg) in segs.iter().enumerate() {
        let PlaceSeg::Field(f) = seg else {
            return None;
        };
        let Ty::Kind(kind) = &ty else { return None };
        ty = program
            .symbols
            .kinds
            .get(kind.as_str())?
            .fields
            .iter()
            .find(|s| s.name == f.text)?
            .ty
            .clone();
        if let Some(t) = optional_ref(Some(&ty)) {
            if !field(i + 1) {
                return None;
            }
            let end = f.token.start + f.text.len();
            return Some(Access {
                through: Through::Field(&p.0.source[start..end]),
                at: start,
                ty: t,
                does,
            });
        }
    }
    None
}

/// The text an access names in its message: the name, or the path.
pub(crate) fn shown<'a>(t: Through<'a>) -> &'a str {
    match t {
        Through::Local(n) | Through::Field(n) | Through::Subscript(n) => n,
    }
}

/// Why an access may be none.
pub(crate) enum Why {
    /// No narrowing reaches it: its type (`its type is Ball?`) or the
    /// spawn that bound it.
    Unnarrowed { spawned: Option<String> },
    /// A narrowing that held before the wait (its text and line) ended
    /// there (rulings ▸ Forty-seventh round 14).
    Waited(String, usize),
}

/// D-OPTIONAL-UNCHECKED at access `a`.
pub(crate) fn diagnostic(
    program: &CheckedProgram<'_>,
    file: usize,
    item: &Item<'_>,
    a: &Access<'_>,
    why: Why,
) -> Diagnostic {
    let name = shown(a.through);
    let scope = item.syntax().text(item.source_text());
    let (reason, remedy) = match (&why, a.through) {
        (Why::Waited(w, line), _) => (
            format!("checked before {w} (:{line})"),
            Some(format!(
                "check it again after the wait: if let {name} {{ … }}, or guard let {name} else {{ … }}"
            )),
        ),
        (Why::Unnarrowed { .. }, Through::Field(_)) => (
            format!("its type is {}", a.ty),
            Some(format!(
                "bind it to a local first, since anything may write a field between statements: if let {} = {name} {{ … }}",
                new_name(a.through, scope)
            )),
        ),
        (Why::Unnarrowed { spawned: Some(s) }, _) => (s.clone(), spawned_remedy(name, a)),
        (Why::Unnarrowed { spawned: None }, _) => (
            format!("its type is {}", a.ty),
            Some(unspawned_remedy(name, a, scope)),
        ),
    };
    let span = program.files[file].span(a.at, a.at + name.len());
    let d = Diagnostic::from_catalog(
        Code::OptionalUnchecked,
        span,
        &[("name", name), ("reason", &reason)],
    )
    .expect("08's template, filled with its holes")
    .with_item(label(item, a.at));
    match remedy {
        Some(r) => d.with_remedy(r),
        None => d,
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
/// Forty-seventh round 8), and the chain form of access `a` (the
/// optional-chaining design ▸ P10): a write chained first, a read's default
/// after the unwrapping. Never an automatic fix: `?.` turns "refused" into
/// "skipped", which is the writer's choice.
fn unspawned_remedy(name: &str, a: &Access<'_>, scope: &str) -> String {
    let unwrap = match (a.through, a.does) {
        (Through::Subscript(s), Does::Kill) => return kill_remedy(s, &binder(&a.ty, scope)),
        (Through::Subscript(s), _) => format!("if let {} = {s} {{ … }}", binder(&a.ty, scope)),
        _ => format!("if let {name} {{ … }}"),
    };
    match (a.does, chained(a)) {
        (Does::Write(_), Some(chain)) => {
            format!("chain it, skipped when none: {chain}, or unwrap it: {unwrap}")
        }
        (Does::Read { .. }, Some(chain)) => {
            format!("unwrap it: {unwrap}, or give a default: {chain}")
        }
        _ if matches!(a.through, Through::Subscript(_)) => format!("unwrap it: {unwrap}"),
        _ => format!("unwrap it: if let {name} {{ … }}, or guard let {name} else {{ … }}"),
    }
}

/// The remedy where a spawn bound `name`: the row's, then the chain form
/// of access `a`, when it has one.
fn spawned_remedy(name: &str, a: &Access<'_>) -> Option<String> {
    let chain = chained(a)?;
    let row = Code::OptionalUnchecked
        .remedy_template()
        .replace("{name}", name);
    Some(match a.does {
        Does::Write(_) => format!("{row}, or chain it, skipped when none: {chain}"),
        _ => format!("{row}, or give a default: {chain}"),
    })
}

/// Access `a` written through a chain: the write with `?.` for its first
/// `.` (`b?.hp = 1`), or the read with its default (`b?.hp ?? 0`); None
/// where it has no such form.
fn chained(a: &Access<'_>) -> Option<String> {
    let name = shown(a.through);
    match a.does {
        Does::Write(line) => {
            let rest = line.get(name.len()..)?;
            rest.starts_with('.').then(|| format!("{name}?{rest}"))
        }
        Does::Read { field, default } => Some(format!("{name}?.{field} ?? {}", default?)),
        Does::Other | Does::Kill => None,
    }
}

/// The name a remedy binds an element of a pool to: its kind's initial,
/// unless `scope` names it (see [`fresh`]).
fn binder(ty: &Ty, scope: &str) -> String {
    let initial = match crate::optional_chain::present(ty) {
        Ty::Kind(k) => k
            .chars()
            .next()
            .map_or("a".into(), |c| c.to_lowercase().to_string()),
        _ => "a".into(),
    };
    fresh(scope, &initial)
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

/// "spawn in shots can fail", or "spawn of Ball can fail" for a kind with
/// no pool.
pub(crate) fn spawn_reason(program: &CheckedProgram<'_>, s: SpawnExpr<'_>) -> String {
    let kind = s.kind_name().map_or("", |k| k.text);
    let pool = s
        .pool()
        .map(|p| p.text)
        .or_else(|| program.symbols.kinds.get(kind).and_then(|k| k.pool));
    match pool {
        Some(p) => format!("spawn in {p} can fail"),
        None => format!("spawn of {kind} can fail"),
    }
}

/// The key a field path is narrowed by within one statement.
pub(crate) fn field_key(text: &str) -> &str {
    text.strip_prefix("self.").unwrap_or(text)
}
