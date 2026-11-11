//! The accesses D-OPTIONAL-UNCHECKED judges, and its diagnostic
//! (optional_flow.rs walks the flow that decides whether each is
//! narrowed).
//!
//! An access is a field read or written (a write counts as a read)
//! through a value of type `Kind?` or `Protocol?`: a local or parameter
//! (`b.vx`), or a field or top-level `var` of that type (`target.vx`,
//! `self.target.vx`, `hero.vx`). `b.alive` is no access: it is a test.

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
}

/// An access to judge: what it reaches through, where that is written
/// (its first byte), and its optional type.
pub(crate) struct Access<'a> {
    pub through: Through<'a>,
    pub at: usize,
    pub ty: Ty,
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
    let n = base.syntax();
    let k = NodeKey::of(file, n);
    let ty = optional_ref(program.expr_types.get(&k))?;
    let at = n.range().0;
    match base {
        Expr::Name(name) => {
            let text = name.name()?.text;
            match program.resolutions.get(&k) {
                Some(Resolution::Local | Resolution::Param) => Some(Access {
                    through: Through::Local(text),
                    at,
                    ty,
                }),
                r if holds_field(r) => Some(Access {
                    through: Through::Field(text),
                    at,
                    ty,
                }),
                _ => None,
            }
        }
        Expr::Field(_) => Some(Access {
            through: Through::Field(n.text().trim()),
            at,
            ty,
        }),
        _ => None,
    }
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
    // A place's type entry is its base's (write.rs ▸ place).
    let mut ty = program.expr_types.get(&k).cloned()?;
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
            });
        }
    }
    None
}

/// The text an access names in its message: the name, or the path.
pub(crate) fn shown<'a>(t: Through<'a>) -> &'a str {
    match t {
        Through::Local(n) | Through::Field(n) => n,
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
    let (reason, remedy) = match (&why, a.through) {
        (Why::Waited(w, line), _) => (
            format!("checked before {w} (:{line})"),
            Some(format!(
                "check it again after the wait: if {name} != none {{ … }}, or bind a new name: if let {} = {name} {{ … }}",
                new_name(a.through)
            )),
        ),
        (Why::Unnarrowed { .. }, Through::Field(_)) => (
            format!("its type is {}", a.ty),
            Some(format!(
                "bind it to a local first, since anything may write a field between statements: if let {} = {name} {{ … }}",
                new_name(a.through)
            )),
        ),
        (Why::Unnarrowed { spawned: Some(s) }, _) => (s.clone(), None),
        (Why::Unnarrowed { spawned: None }, _) => (
            format!("its type is {}", a.ty),
            Some(unspawned_remedy(name, new_name(a.through))),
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
/// name is already that.
fn new_name(t: Through<'_>) -> &'static str {
    match t {
        Through::Local("s") => "t",
        Through::Local(_) => "s",
        Through::Field(path) if path.rsplit('.').next() == Some("t") => "s",
        Through::Field(_) => "t",
    }
}

/// The remedy where no spawn bound `name` (a parameter, a declared
/// `Ball?`), whose `if let {name} = …` would shadow it (rulings ▸
/// Forty-seventh round 7): test it, or bind a name other than its own.
fn unspawned_remedy(name: &str, new: &str) -> String {
    format!(
        "check it: if {name} != none {{ … }}, or bind a new name: if let {new} = {name} {{ … }}"
    )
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
