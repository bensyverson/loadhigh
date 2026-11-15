//! The steps of each body scene_current_calls.rs follows: what its nodes
//! name and what they reach (callables, field defaults, stored templates),
//! read in a [`Mode`].

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node, Place};

use super::Range;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, Of};
use crate::symbols::Def;
use crate::ty::Ty;

/// What a body names and runs, in source order.
pub(super) enum Step<'a> {
    Names(Range, &'a str, &'a str),
    /// A call of the program's callable of this name.
    Calls(Range, &'a str),
    /// A construction, start or read that reaches the body at this index.
    Reaches(Range, usize),
}

impl Step<'_> {
    /// Where the step stands.
    pub fn at(&self) -> Range {
        match *self {
            Step::Names(at, ..) | Step::Calls(at, _) | Step::Reaches(at, _) => at,
        }
    }
}

/// How a walk reads the nodes it meets.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    /// A body: everything counts, a construction's defaults both layers.
    Body,
    /// What runs when a default or a top-level initializer is evaluated:
    /// outside its holes, a construction's defaults' first layer; a read
    /// of a stored template copies it, and counts in [`Mode::Shown`].
    Run,
    /// What a stored template reads when shown: inside its holes as a
    /// body, and outside them only the stored templates it copies and the
    /// constructions whose defaults' templates it holds.
    Shown,
}

/// Where the bodies of each kind are: the stored templates by name, the
/// rows by table (each row's label and body).
pub(super) struct Index<'a> {
    pub stored: HashMap<&'a str, usize>,
    pub rows: HashMap<&'a str, Vec<(Option<&'a str>, usize)>>,
}

/// The steps of top-level `var` or `let` `item`'s initializer in `mode`
/// ([`Mode::Run`] for its start, [`Mode::Shown`] for its stored
/// template); with no initializer, the defaults of its type, through its
/// name.
pub(super) fn initializer<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    index: &Index<'a>,
    file: usize,
    item: &Item<'a>,
    mode: Mode,
) -> Vec<Step<'a>> {
    let Some(b) = item.binding() else {
        return Vec::new();
    };
    if let Some(init) = b.init() {
        return steps(program, defaults, index, file, init.syntax(), mode);
    }
    let Some(name) = b.name() else {
        return Vec::new();
    };
    let Some(ty) = program.symbols.globals.get(name.text) else {
        return Vec::new();
    };
    let at = (name.token.start, name.token.end());
    let layer = usize::from(mode == Mode::Shown);
    defaults
        .of_type(program, ty)
        .iter()
        .map(|&i| Step::Reaches(at, 2 * i + layer))
        .collect()
}

/// The steps of actor or scene `item`'s fields with no default: each
/// starts at its type's defaults, "as if written `R()`" (03 ▸ Records;
/// review rv108 F4), run and shown where the owner runs, through the
/// field's name.
pub(super) fn field_starts<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    item: &Item<'a>,
) -> Vec<Step<'a>> {
    let Some(owner) = item.name().map(|n| n.text) else {
        return Vec::new();
    };
    let sigs = match item.kind {
        ItemKind::Actor => program.symbols.kinds.get(owner).map(|k| &k.fields),
        ItemKind::Scene => program.symbols.scenes.get(owner),
        _ => None,
    };
    let Some(sigs) = sigs else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for f in item.fields().iter().filter(|f| f.default().is_none()) {
        let Some(name) = f.name() else { continue };
        let Some(sig) = sigs.iter().find(|s| s.name == name.text) else {
            continue;
        };
        let at = (name.token.start, name.token.end());
        for &i in defaults.of_type(program, &sig.ty).iter() {
            out.push(Step::Reaches(at, 2 * i));
            out.push(Step::Reaches(at, 2 * i + 1));
        }
    }
    out
}

/// The steps of table `item`'s left-out defaults, which every row takes
/// (review rv108 F3), in `mode`'s layer, through its column list: run
/// when the table is built, at compile time, and shown where a row is
/// read.
pub(super) fn table_defaults<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    item: &Item<'a>,
    mode: Mode,
) -> Vec<Step<'a>> {
    let Some(sig) = item.name().and_then(|n| program.symbols.tables.get(n.text)) else {
        return Vec::new();
    };
    let columns = item.table_columns();
    let at = match (columns.first(), columns.last(), item.name()) {
        (Some(a), Some(b), _) => (a.token.start, b.token.end()),
        (_, _, Some(n)) => (n.token.start, n.token.end()),
        _ => return Vec::new(),
    };
    let given: Vec<&str> = columns.iter().map(|c| c.text).collect();
    let layer = usize::from(mode == Mode::Shown);
    defaults
        .left_out_of_record(program, sig.row, &given)
        .into_iter()
        .map(|i| Step::Reaches(at, 2 * i + layer))
        .collect()
}

/// What the nodes under `n` in `file` name and reach, in source order,
/// read in `mode`.
pub(super) fn steps<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    index: &Index<'a>,
    file: usize,
    n: Node<'a>,
    mode: Mode,
) -> Vec<Step<'a>> {
    // The end of the hole being walked through, or 0.
    let mut hole_end = 0;
    // A table read through a row's label, `lines.A`: its base is that row.
    let mut row_base: Option<Range> = None;
    // The bases of field reads and subscripts whose value holds no text,
    // so cannot show a stored template (review rv108 F5): `r` in `r.n`.
    let mut quiet: HashSet<Range> = HashSet::new();
    let mut out = Vec::new();
    for d in n.node.descendants() {
        let n = Node::new(d, n.source);
        let at = n.range();
        let in_hole = at.0 < hole_end;
        if !in_hole && n.kind() == NodeKind::Hole {
            hole_end = at.1;
            continue;
        }
        if mode == Mode::Run && in_hole {
            continue;
        }
        // Whether the node runs where this body runs: not one a stored
        // template holds outside its holes.
        let live = mode != Mode::Shown || in_hole;
        if live && let Some((scene, field)) = super::super::scene_field(program, file, n) {
            out.push(Step::Names(at, scene, field));
            continue;
        }
        if live && let Some(callee) = callee(program, file, n) {
            out.push(Step::Calls(at, callee));
        }
        for i in defaults.left_out(program, file, n) {
            if matches!(defaults.list[i].of, Of::Param { .. }) {
                continue;
            }
            // A construction that runs here runs its defaults; its
            // defaults' templates are shown here unless it runs at a
            // start, where they are the start's stored template.
            if live {
                out.push(Step::Reaches(at, 2 * i));
            }
            if mode != Mode::Run {
                out.push(Step::Reaches(at, 2 * i + 1));
            }
        }
        // A read of a stored template: what it shows, where it is read
        // (in a body or a hole) or copied (into a template); a start's
        // copy is its stored template's.
        if mode != Mode::Run {
            if matches!(n.kind(), NodeKind::FieldExpr | NodeKind::IndexExpr)
                && (quiet.contains(&at) || holds_no_text(program, file, n))
                && let Some(base) = n.children().next()
            {
                quiet.insert(base.range());
            }
            if !quiet.contains(&at) {
                out.extend(stored_reads(program, index, file, n, &mut row_base));
            }
        }
    }
    out
}

/// Whether expression `n` in `file` has a type no text can be part of
/// (a number, a flag, an enum), so reading it shows no template. A type
/// the checker did not record may.
fn holds_no_text(program: &CheckedProgram<'_>, file: usize, n: Node<'_>) -> bool {
    let Some(ty) = program.expr_types.get(&NodeKey::of(file, n)) else {
        return false;
    };
    let syms = &program.symbols;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut todo = vec![ty];
    while let Some(ty) = todo.pop() {
        match ty {
            Ty::Unit
            | Ty::Bool
            | Ty::Int(_)
            | Ty::IntLit(_)
            | Ty::FixedLit
            | Ty::Fx
            | Ty::Px
            | Ty::V2
            | Ty::Vel2
            | Ty::Enum(_)
            | Ty::Tile(_)
            | Ty::Index(..)
            | Ty::Frame(_)
            | Ty::Anim(_) => {}
            Ty::Optional(t) | Ty::Array(t, _) | Ty::Ring(t, _) => todo.push(t),
            Ty::Record(r) => {
                if seen.insert(r) {
                    todo.extend(
                        syms.records
                            .get(r.as_str())
                            .into_iter()
                            .flatten()
                            .map(|f| &f.ty),
                    );
                }
            }
            Ty::Union(u) => {
                if seen.insert(u) {
                    let variants = syms.unions.get(u.as_str()).into_iter().flatten();
                    todo.extend(variants.flat_map(|v| v.fields.iter().map(|f| &f.ty)));
                }
            }
            // A row stands for its record (03 ▸ Tables).
            Ty::Row(t, _) => match syms.tables.get(t.as_str()) {
                Some(sig) if seen.insert(sig.row) => {
                    todo.extend(
                        syms.records
                            .get(sig.row)
                            .into_iter()
                            .flatten()
                            .map(|f| &f.ty),
                    );
                }
                Some(_) => {}
                None => return false,
            },
            _ => return false,
        }
    }
    true
}

/// The stored templates node `n` in `file` reads: a top-level `var` or
/// `let` it names, or a table's rows, through a row's label (`lines.A`)
/// when it has one, else every row. `row_base` keeps the base of such a
/// labeled read, met before its base.
fn stored_reads<'a>(
    program: &CheckedProgram<'a>,
    index: &Index<'a>,
    file: usize,
    n: Node<'a>,
    row_base: &mut Option<Range>,
) -> Vec<Step<'a>> {
    let at = n.range();
    let res = |m: Node<'_>| program.resolutions.get(&NodeKey::of(file, m));
    match n.kind() {
        NodeKind::FieldExpr => {
            let Some(base) = n.children().next() else {
                return Vec::new();
            };
            if base.kind() != NodeKind::NameRef || res(base) != Some(&Resolution::Item(Def::Table))
            {
                return Vec::new();
            }
            let member = n.words().last().map(|w| w.text);
            let rows = index.rows.get(base.text().trim());
            let Some(&(_, b)) =
                rows.and_then(|r| r.iter().find(|(l, _)| l.is_some() && *l == member))
            else {
                return Vec::new();
            };
            *row_base = Some(base.range());
            vec![Step::Reaches(at, b)]
        }
        NodeKind::NameRef => {
            let name = n.text().trim();
            match res(n) {
                Some(Resolution::Item(Def::Var | Def::Const)) => index
                    .stored
                    .get(name)
                    .map(|&b| vec![Step::Reaches(at, b)])
                    .unwrap_or_default(),
                Some(Resolution::Item(Def::Table)) if *row_base != Some(at) => index
                    .rows
                    .get(name)
                    .map(|rows| rows.iter().map(|&(_, b)| Step::Reaches(at, b)).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// The program's `proc`, `task` or `fn` that call `n` calls, bare or
/// awaited: never a std module's member, which names no scene of the
/// program.
fn callee<'a>(program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Option<&'a str> {
    let at = match n.kind() {
        NodeKind::CallExpr => n
            .children()
            .next()
            .filter(|c| c.kind() == NodeKind::NameRef)?,
        NodeKind::CallStmt | NodeKind::WaitExpr => {
            let p = n.child(NodeKind::Place)?;
            Place(p).segments().is_empty().then_some(p)?
        }
        _ => return None,
    };
    match program.resolutions.get(&NodeKey::of(file, at)) {
        Some(Resolution::Item(Def::Proc | Def::Task | Def::Fn)) => {
            at.words().next().map(|w| w.text)
        }
        _ => None,
    }
}
