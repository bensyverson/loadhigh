//! The elaborator's plain state: the resolver's names, the enclosing body's
//! frame, and what elaboration writes besides the tree.

use std::collections::{HashMap, HashSet};

use ldh_diag::Diagnostic;
use ldh_ir::ast::{CstKey, Origin, Span, Type};

use crate::program::Resolution;
use crate::ty::Ty;

use super::super::resolve::{Res, Slot};
use super::infer_locals;

/// A construct the elaborator could not type that is no error in the
/// program: a fault of the checker, which the tests fail on.
#[derive(Debug, Clone)]
pub(crate) struct Defect {
    pub origin: Origin,
    pub what: String,
}

/// The names of a program as the resolver gave them (core_lang/resolve/),
/// by the origin of the node that wrote each.
#[derive(Default)]
pub(crate) struct Names {
    pub by_origin: HashMap<Origin, Res>,
    /// Where (file, start) each D-UNKNOWN-NAME the resolver reported
    /// starts, which records no resolution. By start alone: the resolver
    /// reports a name once, where a compound assignment's read of its place
    /// spans the whole place (resolve/mod.rs ▸ unknown_at).
    pub unknown: HashSet<(String, usize)>,
    /// The resolver's binder slots, hidden locals' slots and slots used
    /// per item (resolve/mod.rs ▸ Resolved).
    pub binders: HashMap<(u32, u32, u32), Slot>,
    pub temps: HashMap<(u32, u32, u32), Slot>,
    pub item_slots: HashMap<(u32, u32), u32>,
    /// Each local slot's names by file, in source order (literal_fix.rs).
    pub by_slot: HashMap<(u32, Slot), Vec<Origin>>,
}

impl Names {
    /// The names of local `slot` in `file` within bytes `from..to`.
    pub fn slot_names(&self, file: u32, slot: Slot, from: u32, to: u32) -> &[Origin] {
        let Some(all) = self.by_slot.get(&(file, slot)) else {
            return &[];
        };
        let lo = all.partition_point(|o| o.span.start < from);
        let hi = all.partition_point(|o| o.span.start < to);
        &all[lo..hi.max(lo)]
    }
}

/// The types of the enclosing body's locals and parameters, which the
/// statements leaf fills as it binds them, and what `place` reads to judge
/// a write.
#[derive(Default)]
pub(crate) struct Frame {
    pub locals: HashMap<Slot, Type>,
    pub params: Vec<Type>,
    /// The locals bound by `let`, an event's binder or an array rule, which
    /// no write may reach (D-LET-REASSIGNED).
    pub fixed: HashSet<Slot>,
    /// Of `fixed`, the locals a `let` statement of one name declares, by
    /// that statement's origin: where D-LET-REASSIGNED's fix writes `var`.
    pub let_decls: HashMap<Slot, Origin>,
    /// Each parameter's name and whether it is `inout` (D-PARAM-READONLY).
    pub param_names: Vec<(String, bool)>,
    /// The enclosing callable's name, as D-PARAM-READONLY names it.
    pub callable: String,
    /// The actor or scene whose fields the body names bare.
    pub owner: Option<ldh_ir::ast::Owner>,
    /// The names of the fields of the owner it was taken for, which every
    /// remedy's fresh binder skips (never_none.rs ▸ each_binder_at).
    pub owner_fields: Option<(Option<ldh_ir::ast::Owner>, HashSet<String>)>,
    /// Where the body stands, which a few built-ins depend on (rulings ▸
    /// Sixty-second round): `tear`, `lag` and `oam` only in a test, `line`
    /// only in a raster band.
    pub region: Region,
    /// The body's locals as the typed AST declares them, by slot
    /// (stmts.rs); a slot never bound stays None.
    pub decl_locals: Vec<Option<ldh_ir::ast::Local>>,
    /// The names an `if let NAME` or `guard let NAME` narrowed, innermost
    /// last, each with where its clause names it: a read of `NAME` reads
    /// the narrowed slot (binders.rs), a `let` (D-LET-REASSIGNED).
    /// A field or top-level `var` so named (D-UNWRAP-NOT-LOCAL, the
    /// resolver's) is an entry too, with no slot of its own, so it is
    /// scoped as a narrowing is: its uses there draw no second report
    /// (binders.rs ▸ field_unwrapped; review rv67a F11).
    pub narrowed: Vec<(Res, ldh_ir::ast::LocalSlot, Type, Origin)>,
    /// The next slot no resolver binder took, for a narrowed name.
    pub next_slot: u32,
    /// Why each local a `spawn` bound may be none (unchecked.rs).
    pub spawned: HashMap<Slot, String>,
    /// Each name an early exit on `== none` tested in a block around here,
    /// with that exit's block as a remedy shows it and the byte where the
    /// exit ends (unchecked.rs).
    pub exits: Vec<(Res, String, u32)>,
    /// The enclosing callable's result type, which `return` meets.
    pub returns: Option<Type>,
    /// The file and the start of the item being elaborated: the keys of
    /// [`Names::temps`].
    pub file: u32,
    pub item_start: u32,
    /// The body's literal-only locals (infer_locals.rs).
    pub literal: infer_locals::LiteralLocals,
    /// The binders left unbound by a fault reported where they were bound
    /// (a pattern's refused value, a handler of an undeclared event): a
    /// read is Unknown (part 12 ▸ Unknown is poison).
    pub untyped: HashSet<Slot>,
}

/// Where an expression's body stands, as the built-ins that are legal
/// only somewhere need it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Region {
    /// A script, a callable's body, a declaration's value.
    #[default]
    Body,
    /// A `test` block.
    Test,
    /// A raster band's expression.
    Band,
}

/// What elaboration writes besides the tree.
#[derive(Default)]
pub(crate) struct Output {
    pub diags: Vec<Diagnostic>,
    pub defects: Vec<Defect>,
    pub expr_types: HashMap<CstKey, Ty>,
    pub resolutions: HashMap<CstKey, Resolution>,
    /// The side-table type of each name an `if let` or `guard let`
    /// narrowed, read where it is narrowed: its binding's optional, which
    /// the CST passes' flow walk narrows itself (part 12 ▸ The pipeline;
    /// optional_flow.rs), as today's tables gave it.
    pub unnarrowed: HashMap<CstKey, Ty>,
    /// Each member read through a narrowed name, or through such a member,
    /// whose `unnarrowed` entry is Unknown: the links the flow walk reads
    /// from that name itself (unwrapped_chain.rs). An Unknown link not here
    /// is poison under a reported error, such as a chain past the depth
    /// limit, and no such link.
    pub narrowed_links: HashSet<CstKey>,
    /// Each named optional reference passed or stored where a plain
    /// reference is expected, for the flow walk (side_tables.rs ▸
    /// note_passed).
    pub optional_passed: HashSet<CstKey>,
    /// Each diagnostic reported, so the same one is not reported twice:
    /// the values folded from an `if` of literals share their operation's
    /// origin, and one fault there is one error (part 12 ▸ Unknown is
    /// poison; review rv46 M9).
    pub seen: HashSet<String>,
    /// The spans of the diagnostics that are the only report of their
    /// fault, which no check of the walk sees (a pool parameter's kind that
    /// names nothing): the checker keeps them beside the walk's errors
    /// (owners.rs ▸ merge; review rv70 F2).
    pub sole: HashSet<(u32, Span)>,
    /// The diagnostics of the checks moved here from the walk over the CST
    /// (moved_checks.rs), also in `diags`: the checker keeps them whatever
    /// else it reports (owners.rs ▸ merge).
    pub kept: Vec<Diagnostic>,
    /// The resolver's D-UNKNOWN-NAME reports, by file and start, that a
    /// moved check gave its own error for instead (bare_members.rs): the
    /// program drops them from the resolver's diagnostics.
    pub withdrawn: HashSet<(String, usize)>,
}
