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

pub(crate) use crate::optional_remedy::{
    Why, Wording, fresh, item_scope, kill_remedy, reason_and_remedy,
};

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
    match crate::optional_chain::present(ty) {
        Ty::Kind(k) | Ty::Protocol(k) => member_of_named(&program.symbols, k.as_str(), name),
        _ => crate::builtins::actor_field(name).unwrap_or(Ty::Unknown),
    }
}

/// The type of member `name` of a reference to the kind or protocol
/// named `of`, a root `Actor` field included.
fn member_of_named(symbols: &crate::symbols::Symbols<'_>, of: &str, name: &str) -> Ty {
    let kind = symbols
        .kinds
        .get(of)
        .and_then(|s| s.fields.iter().find(|f| f.name == name))
        .map(|f| f.ty.clone());
    let protocol = || {
        symbols
            .protocols
            .get(of)
            .and_then(|fs| fs.iter().find(|f| f.name == name))
            .map(|f| f.ty.clone())
    };
    kind.or_else(protocol)
        .or_else(|| crate::builtins::actor_field(name))
        .unwrap_or(Ty::Unknown)
}

/// The default a remedy offers for member `field` of a reference to the
/// kind or protocol named `of`, for the elaborator (elab/unchecked.rs).
pub(crate) fn read_default(
    symbols: &crate::symbols::Symbols<'_>,
    of: &str,
    field: &str,
) -> Option<&'static str> {
    default_of(&member_of_named(symbols, of, field))
}

/// The assignment written from byte `start` of `source`, when the place
/// ending at byte `end` is its target: to the end of the line, short of a
/// comment and of a `}` that closes a block around it (`if t { b.vx = 1
/// }` on one line, which since rulings ▸ Seventy-sixth round 1 draws this
/// code where `t` tests `b`).
pub(crate) fn assignment(source: &str, start: usize, end: usize) -> Option<&str> {
    let line_end = source[end..].find('\n').map_or(source.len(), |i| end + i);
    let line = &source[start..line_end];
    let line = line.split("//").next().unwrap_or(line);
    let mut depth = 0usize;
    let close = line.char_indices().find_map(|(i, c)| match c {
        '{' => {
            depth += 1;
            None
        }
        '}' if depth == 0 => Some(i),
        '}' => {
            depth -= 1;
            None
        }
        _ => None,
    });
    let line = line[..close.unwrap_or(line.len())].trim_end();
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
        Expr::Field(f) if !of_pool(program, file, f) => Through::Field(text),
        _ => Through::Subscript(text),
    };
    Some(Access {
        through,
        at: n.range().0 + (n.text().len() - n.text().trim_start().len()),
        ty,
        does: Does::Kill,
    })
}

/// Whether `f` is a pool's member (`rocks.first`), a value no write
/// between statements changes and no flow narrows, as a subscript.
fn of_pool(program: &CheckedProgram<'_>, file: usize, f: FieldExpr<'_>) -> bool {
    f.base().is_some_and(|b| {
        let k = NodeKey::of(file, b.syntax());
        matches!(
            program.resolutions.get(&k),
            Some(Resolution::Item(Def::Pool))
        ) || matches!(program.expr_types.get(&k), Some(Ty::Array(_, None)))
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

/// D-OPTIONAL-UNCHECKED at access `a`.
pub(crate) fn diagnostic(
    program: &CheckedProgram<'_>,
    file: usize,
    item: &Item<'_>,
    a: &Access<'_>,
    why: Why,
) -> Diagnostic {
    let name = shown(a.through);
    let initial = match crate::optional_chain::present(&a.ty) {
        Ty::Kind(k) => k
            .chars()
            .next()
            .map_or("a".into(), |c| c.to_lowercase().to_string()),
        _ => "a".into(),
    };
    let w = Wording {
        through: a.through,
        ty: a.ty.to_string(),
        initial,
        does: a.does,
        scope: item.syntax().text(item.source_text()),
    };
    let (reason, remedy) = reason_and_remedy(&w, &why);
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

/// "spawn in shots can fail", or "spawn of Ball can fail" for a kind with
/// no pool.
pub(crate) fn spawn_reason(program: &CheckedProgram<'_>, s: SpawnExpr<'_>) -> String {
    let kind = s.kind_name().map_or("", |k| k.text);
    spawn_reason_of(&program.symbols, kind, s.pool().map(|p| p.text))
}

/// [`spawn_reason`] of a spawn of `kind` into `pool` as written, for the
/// elaborator too (elab/unchecked.rs).
pub(crate) fn spawn_reason_of(
    symbols: &crate::symbols::Symbols<'_>,
    kind: &str,
    pool: Option<&str>,
) -> String {
    let pool = pool.or_else(|| symbols.kinds.get(kind).and_then(|k| k.pool));
    match pool {
        Some(p) => format!("spawn in {p} can fail"),
        None => format!("spawn of {kind} can fail"),
    }
}

/// The key a field path is narrowed by within one statement.
pub(crate) fn field_key(text: &str) -> &str {
    text.strip_prefix("self.").unwrap_or(text)
}
