//! The steps of each body scene_current_calls.rs follows: what its nodes
//! name and what they reach (callables, field defaults, stored templates),
//! read in a [`Mode`] (template_walk.rs).

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node, Place};

use super::Range;
use crate::global_writes::{When, Writes};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::ShownParams;
use crate::start_reach::Defaults;
use crate::symbols::Def;
pub(super) use crate::template_walk::Mode;
use crate::template_walk::{Layer, Stored, Walker};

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

/// Where the bodies of each kind are: the stored templates by name, the
/// rows by table (each row's label and body), each labeled row by its
/// table and label (the first of each), each table's body that reaches
/// all its rows, and the first write's body, the others after it in
/// order; the parameters each `fn` shows, and the writes into `var`s.
pub(super) struct Index<'s, 'a> {
    pub stored: HashMap<&'a str, usize>,
    pub rows: HashMap<&'a str, Vec<(Option<&'a str>, usize)>>,
    pub labels: HashMap<(&'a str, &'a str), usize>,
    pub tables: HashMap<&'a str, usize>,
    pub wrote: usize,
    pub shown: &'s ShownParams<'a>,
    pub writes: &'s Writes<'a>,
}

impl<'a> Index<'_, 'a> {
    /// The body `var` `name` is read through at `at` in declaration order,
    /// or with none anywhere: the latest write into it there
    /// (global_writes.rs; review rv136 F1), else its stored template.
    pub fn global(&self, name: &str, at: Option<When>) -> Option<usize> {
        match self.writes.as_of(name, at) {
            Some(k) => Some(self.wrote + k),
            None => self.stored.get(name).copied(),
        }
    }
}

/// The steps of top-level `var` or `let` `item`'s initializer in `mode`
/// ([`Mode::Run`] for its start, [`Mode::Shown`] for its stored
/// template); with no initializer, the defaults of its type, through its
/// name.
pub(super) fn initializer<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    index: &Index<'_, 'a>,
    file: usize,
    item: &Item<'a>,
    mode: Mode,
) -> Vec<Step<'a>> {
    let Some(b) = item.binding() else {
        return Vec::new();
    };
    if let Some(init) = b.init() {
        return steps(program, defaults, index, file, init.syntax(), mode, true);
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

/// The steps of write `k` into a `var` (global_writes.rs; review rv136
/// F1): the arguments it stores, read as a stored template is, each `var`
/// passed by place as it stands at the call, the parameter defaults it
/// stores as shown arguments, and, for a write in a top-level
/// initializer, what the `var` held before it, through the call.
pub(super) fn wrote<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    index: &Index<'_, 'a>,
    k: usize,
) -> Vec<Step<'a>> {
    let w = &index.writes.list[k];
    let at = w.when.map(|_| (w.file, w.at.0));
    let mut out = Vec::new();
    for &arg in &w.args {
        out.extend(steps(
            program,
            defaults,
            index,
            w.file,
            arg,
            Mode::Shown,
            at.is_some(),
        ));
    }
    for &place in &w.places {
        out.extend(index.global(place, at).map(|b| Step::Reaches(w.at, b)));
    }
    out.extend(w.defaults.iter().map(|&i| Step::Reaches(w.at, 2 * i + 1)));
    if at.is_some() {
        let before = match w.before {
            Some(j) => Some(index.wrote + j),
            None => index.stored.get(w.global).copied(),
        };
        out.extend(before.map(|b| Step::Reaches(w.at, b)));
    }
    out
}

/// What the nodes under `n` in `file` name and reach, in source order,
/// read in `mode` (template_walk.rs); `dated` when they run at a
/// top-level initializer, so read each `var` as it stands there.
pub(super) fn steps<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    index: &Index<'_, 'a>,
    file: usize,
    n: Node<'a>,
    mode: Mode,
    dated: bool,
) -> Vec<Step<'a>> {
    let walker = Walker {
        program,
        defaults,
        shown: index.shown,
    };
    let has_row = |table: &str, label: &str| index.labels.contains_key(&(table, label));
    let mut out = Vec::new();
    walker.walk(file, n, mode, has_row, |m| {
        let n = m.node;
        let at = n.range();
        if m.live
            && let Some((scene, field)) = super::super::scene_field(program, file, n)
        {
            out.push(Step::Names(at, scene, field));
            return;
        }
        if m.live
            && let Some(callee) = callee(program, file, n)
        {
            out.push(Step::Calls(at, callee));
        }
        // A default's first layer is what it runs; its second the template
        // a record's or payload's holds, or a parameter's read as a shown
        // argument.
        for (i, layer) in m.defaults {
            out.push(Step::Reaches(at, 2 * i + usize::from(layer != Layer::Run)));
        }
        // A read of a stored template: what it shows, where it is read
        // (in a body or a hole) or copied (into a template); a start's
        // copy is its stored template's.
        match m.stored {
            Some(Stored::Global(name, _)) => {
                let when = dated.then_some((file, at.0));
                out.extend(index.global(name, when).map(|b| Step::Reaches(at, b)));
            }
            // Every row, through the table's one body (review rv133 F2).
            Some(Stored::Rows(table)) => {
                out.extend(index.tables.get(table).map(|&b| Step::Reaches(at, b)));
            }
            Some(Stored::Row(table, label)) => {
                let row = index.labels.get(&(table, label));
                out.extend(row.map(|&b| Step::Reaches(at, b)));
            }
            None => {}
        }
    });
    out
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
