//! The elaborator (design part 12 ▸ Typing): the one function every
//! expression position types through, `check(e, want)`, over the Core,
//! giving a typed-AST expression. Built so far: its skeleton, the three
//! judges `fit` (fit.rs), `operands` (operands.rs, the unary and binary
//! operators) and `place` (place.rs), and every expression form but a
//! spawn, an `await` and the `map` forms: literals, names (an owner's
//! field and `self` from the frame's owner, names.rs), the `if`
//! expression, member reads and indexes (members.rs, chains.rs), `?.`
//! and `??` (chains.rs), casts (casts.rs), calls (calls.rs,
//! call_args.rs, builtin_calls.rs), and the forms typed by their expected
//! type (contextual.rs, constructs.rs). Those three, and the cases a
//! form's file names as not yet elaborated, take a checker defect the
//! tests see ([`Elab::not_yet`] and kin), never a silent Unknown (rulings
//! ▸ Fifty-eighth round).
//!
//! As it goes it writes the CST passes' side tables (`expr_types`,
//! `resolutions`) for each node with a CST counterpart, Unknown included;
//! a hidden node writes nothing (part 12 ▸ The pipeline, Revision 1). Not
//! wired into [`crate::check`]: the test hook is debug.rs.
//!
//! `check` recurses once per nesting level of the Core, which the
//! desugarer bounds (expr.rs ▸ MAX_EXPR_DEPTH), so each arm of its match
//! is one call to an out-of-line helper and its frame stays small.

mod arms_optional;
mod array_rule;
mod asset_checks;
mod asset_data;
mod asset_forms;
mod asset_maps;
mod asset_members;
mod bare_members;
mod beside_literal;
mod binder_annotation;
mod binders;
mod blit_bounds;
mod bodies;
mod builtin_calls;
mod builtin_names;
mod call_alias;
mod call_args;
mod calls;
mod cast_refusals;
mod casts;
mod chain_links;
mod chains;
mod collection_compare;
mod compare_barrier;
mod compound_report;
mod constant_count;
mod constructs;
mod contextual;
pub(crate) mod debug;
pub(crate) mod debug_body;
pub(crate) mod debug_program;
mod decl_types;
mod decls;
mod dialog_choice;
mod emit_values;
mod error_nodes;
mod events;
pub(crate) mod exact;
mod fields;
mod fit;
mod fit_literal;
mod fit_typed;
mod fixed_rows;
mod flow;
mod forms;
mod game_decl;
mod gap_decls;
mod gap_refusals;
mod handlers;
mod hud_overlay;
mod if_expr;
mod infer_locals;
mod legend_args;
mod let_clause;
mod literal;
mod literal_fix;
mod member_decls;
mod members;
mod method_calls;
mod min_max_n;
mod moved_checks;
mod moved_forms;
mod moved_values;
mod names;
mod never_none;
mod no_value;
mod none_positions;
mod operands;
mod operands_arms;
mod operands_beside;
mod operands_context;
mod operands_fold;
mod operands_none;
mod operands_pair;
mod operands_pending;
mod operands_poison;
mod operands_range;
mod operands_remedy;
mod operands_report;
mod operands_set;
mod operands_shift;
mod operands_unary;
mod pattern_checks;
mod patterns;
mod payload_checks;
mod place;
mod place_base;
mod pool_kind;
mod pool_params;
pub(crate) mod program;
mod program_decls;
mod program_facts;
mod raster_index;
mod report;
mod scene_fields;
mod scene_settings;
mod shape_refusals;
mod side_tables;
mod spawns;
mod sprite_parts;
mod std_merge;
pub(crate) use std_merge::reached as std_reached;
mod std_names;
mod stmt_forms;
mod stmt_leaves;
mod stmts;
mod tables;
mod temp_want;
mod template;
#[cfg(test)]
mod tests;
mod text_bounds;
mod text_compare;
mod tile_calls;
mod unchecked;
mod union_compare;
mod untyped_globals;
mod want;
mod work;

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{CstKey, Origin, Span, Type};
use ldh_syntax::Parse;
use ldh_syntax::ast::BinOp;

use crate::program::Resolution;
use crate::ty::Ty;

use super::resolve::{Res, Slot};
use super::tree::{Expr, ExprKind};

pub(crate) use decls::Decls;
pub(crate) use want::{Site, Want};
pub(crate) use work::{Lit, Reported, Val, Work};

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

pub(crate) struct Elab<'a, 's> {
    pub files: &'a [Parse],
    pub decls: &'s Decls<'a, 's>,
    pub names: &'s Names,
    pub frame: Frame,
    /// A quiet sink: diagnostics and side-table entries are dropped (the
    /// inferences call `check` so, part 12 ▸ Inference that stays); an
    /// error still yields Unknown.
    pub quiet: bool,
    /// The `want` of the next hidden local's value, from the write that
    /// reads it (temp_want.rs).
    pub temp_want: Option<(super::tree::Temp, Want)>,
    /// A chain write's link through a narrowed name was just bound to a
    /// temporary, whose place records the binding's optional (flow.rs ▸
    /// let_clause; place_base.rs).
    pub chain_narrowed: bool,
    /// The item a diagnostic names, as today's checker words it.
    pub label: String,
    /// The scene whose script or handlers are being elaborated, which a
    /// text's layer and rows are judged by (hud_overlay.rs).
    pub scene_layer: Option<hud_overlay::SceneLayer>,
    /// Whether this item's D-NESTING-TOO-DEEP is reported (once per item,
    /// depth_limit.rs).
    pub too_deep_reported: bool,
    /// The shift being typed straight into an integer place, and that
    /// place's type, which a shifted literal's remedy names (operands_fold.rs
    /// ▸ shifted_type).
    pub shift_place: Option<(Origin, ldh_tables::Scalar)>,
    /// The `if` being typed as an operand beside a typed integer partner,
    /// and the partner's type, which the remedy for its mixed arms casts
    /// them to (operands_arms.rs ▸ arms_remedy).
    pub arm_partner: Option<(Origin, ldh_tables::Scalar)>,
    /// The element type of each `any`/`all` whose predicate is being
    /// typed, innermost last: what `it` names (builtin_names.rs).
    pub it_pools: Vec<Type>,
    /// Whether today's checker accepted the program: a refusal that is no
    /// judge's (a pattern's shape) is then a defect of the elaborator, else
    /// today's checker reported it (patterns.rs ▸ elsewhere).
    pub old_clean: bool,
    /// The program's Core: the declared events (events.rs), and the
    /// written parentheses (Program::parens). None in the unit tests.
    pub core: Option<&'s super::stmt::Program<'a>>,
    /// Each declared event, by name (events.rs; rulings ▸ Eighty-first
    /// round 4).
    pub events: HashMap<String, events::Declared>,
    /// Each event's id, declared or named by an `emit` or a handler:
    /// events in name order.
    pub event_ids: HashMap<String, u32>,
    /// Each untyped top-level `let` that is no constant, typed by its value
    /// (untyped_globals.rs).
    pub untyped_globals: HashMap<String, Type>,
    /// Each top-level `let` or `var` whose written type failed and whose
    /// declaration reports it, poison where it is used (untyped_globals.rs).
    pub failed_globals: HashSet<String>,
    /// Each field, (owner, field), whose written type failed with a
    /// report where its default was judged, so the skeleton's gap for it
    /// is that report's (program.rs ▸ defaults).
    pub field_types_reported: HashSet<(String, String)>,
    /// Which parameters each callable writes (exclusivity.rs ▸
    /// program_writes), which D-INOUT-UNMARKED's fix weighs
    /// (call_alias.rs); empty where the caller sets none.
    pub param_writes: HashMap<&'a str, Vec<bool>>,
    /// Each unmarked `inout` argument whose place its callee writes
    /// otherwise or reads (effects/by_value.rs ▸ lent_overlaps), where
    /// D-INOUT-UNMARKED's fix is withheld (call_alias.rs); empty where the
    /// caller sets none.
    pub lent_overlaps: HashMap<crate::effects::SourceRange, crate::effects::Lent>,
    /// Each file's own view of the symbols, by file, where it lacks a
    /// `use` another file writes (use_scope.rs; decl_types.rs); empty, or
    /// None for a file, where the program's symbols are its view.
    pub file_syms: Vec<Option<Box<crate::symbols::Symbols<'a>>>>,
    /// The declarations, by file and span, refused before elaboration (a
    /// written type, decl_types.rs; an rng's seed, stmt_forms.rs): a gap of
    /// one is that refusal's, no defect (program.rs).
    pub refused_decls_at: HashSet<(ldh_ir::ast::FileId, ldh_ir::ast::Span)>,
    /// Every CST node where a body can wait, and each kind some `kill` can
    /// kill (the effect pass's wait_nodes and killable): whether a `guard
    /// let` remedy, followed, would unwrap to its block's end
    /// (unchecked.rs ▸ note_early_exit). Empty where the caller sets none.
    pub wait_nodes: HashSet<crate::program::NodeKey>,
    pub killable: HashSet<String>,
    /// The words of the item a remedy's binder was last made fresh in
    /// (optional_remedy.rs ▸ ItemWords; review rv66b Q1).
    pub taken: crate::optional_remedy::ItemWords<'a>,
    /// What the early-exit remedy asks of the tree of the item (by file)
    /// it last asked in (early_exit.rs ▸ ExitIndex; unchecked.rs ▸
    /// with_exit_index).
    pub exit_index: std::cell::RefCell<Option<(usize, crate::early_exit::ExitIndex<'a>)>>,
    /// Each file's CST nodes by (start, end, kind), built on the first
    /// lookup (moved_checks.rs ▸ cst_node): descending from the root
    /// scanned every item, and every statement of a body, per lookup.
    pub cst_index: std::cell::RefCell<Vec<Option<moved_checks::CstIndex<'a>>>>,
    /// How many Error nodes the loud pass put in the tree (part 12 ▸ The
    /// typed AST, Revision 65): a program with any is refused.
    pub errors: u32,
    /// The match arm whose one expression is being typed as a statement
    /// (flow.rs ▸ arm_value): no value is asked of it, so a call of no
    /// result there is no D-NO-RESULT.
    pub arm_statement: Option<Origin>,
    /// The sides of each `==` and `!=` and the cells of a column of a
    /// union with a payload, where a payload variant written bare is that
    /// refusal's error, not its own (union_compare.rs).
    pub payload_quiet: HashSet<Origin>,
    /// Each record's barriers to `==`, found once (compare_barrier.rs).
    pub compare_memo: compare_barrier::Memo,
    pub out: Output,
}

impl<'a, 's> Elab<'a, 's> {
    pub fn new(files: &'a [Parse], decls: &'s Decls<'a, 's>, names: &'s Names) -> Self {
        Elab {
            files,
            decls,
            names,
            frame: Frame::default(),
            quiet: false,
            temp_want: None,
            chain_narrowed: false,
            label: String::new(),
            scene_layer: None,
            too_deep_reported: false,
            shift_place: None,
            arm_partner: None,
            it_pools: Vec::new(),
            old_clean: true,
            core: None,
            events: HashMap::new(),
            event_ids: HashMap::new(),
            untyped_globals: HashMap::new(),
            failed_globals: HashSet::new(),
            field_types_reported: HashSet::new(),
            param_writes: HashMap::new(),
            lent_overlaps: HashMap::new(),
            file_syms: Vec::new(),
            refused_decls_at: HashSet::new(),
            wait_nodes: HashSet::new(),
            killable: HashSet::new(),
            taken: Default::default(),
            exit_index: Default::default(),
            cst_index: Default::default(),
            errors: 0,
            arm_statement: None,
            payload_quiet: HashSet::new(),
            compare_memo: Default::default(),
            out: Output::default(),
        }
    }

    /// Types `e` against `want`: the only way an expression is typed.
    pub fn check(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        if let Want::Exactly(Type::Error, _) = want {
            return self.against_error(e);
        }
        // What a literal-only local's remedy weighs (literal_fix.rs); the
        // tests live in the out-of-line helpers to keep this frame small.
        self.note_local_use(e, want);
        let v = match &e.kind {
            ExprKind::If(c, a, b) => return self.if_expr(e, c, a, b, want),
            ExprKind::Binary(BinOp::Shl | BinOp::Shr, ..) if matches!(want, Want::Exactly(Type::Scalar(s), _) if s.integer() || s.fixed()) =>
            {
                return self.shift_into(e, want);
            }
            _ if Self::is_no_value_form(e) => return self.no_value_form(e, want),
            ExprKind::Binary(..) if Self::beside_literal(e, want) => self.literal_partner(e, want),
            // A form typed by its expected type (part 12 ▸ Positions).
            ExprKind::Member(_)
            | ExprKind::Tuple(_)
            | ExprKind::List(_)
            | ExprKind::Rule { .. }
            | ExprKind::Call(_)
            | ExprKind::Field(..)
            | ExprKind::Unary(..)
            | ExprKind::Name(_) => self.contextual(e, want),
            _ => self.form(e),
        };
        self.record(e.origin, &v.work());
        self.capture_local_write(e.origin, &v);
        // An inlined constant's use is a name in the CST, which today's
        // walk resolves to its `let` (review rv44).
        if e.origin.sugar == Some(ldh_ir::ast::Sugar::Constant) {
            self.resolved(e.origin, Res::Item(crate::symbols::Def::Const));
        }
        self.fit(v, want)
    }

    /// Shift `e` straight into the integer place `want` names, which a
    /// literal's remedy may name (rulings ▸ Fifty-second round 5).
    #[inline(never)]
    fn shift_into(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        let place = match want {
            Want::Exactly(Type::Scalar(s), _) => Some((e.origin, *s)),
            _ => None,
        };
        let saved = std::mem::replace(&mut self.shift_place, place);
        let v = self.form(e);
        self.shift_place = saved;
        self.record(e.origin, &v.work());
        self.fit(v, want)
    }

    /// `check(e, Nothing)`.
    pub fn synth(&mut self, e: &Expr<'a>) -> Val {
        self.check(e, &Want::Nothing)
    }

    /// The value of form `e`, before it meets its want.
    fn form(&mut self, e: &Expr<'a>) -> Val {
        match &e.kind {
            ExprKind::Lit(kind, text) => self.literal(*kind, text, e.origin),
            ExprKind::Folded(v) => Val::Lit {
                lit: match *v {
                    super::tree::Folded::Int(v) => Lit::Int(v),
                    super::tree::Folded::Fixed(r) => Lit::Exact(r),
                },
                origin: e.origin,
            },
            ExprKind::Name(text) => self.name(text, e.origin),
            ExprKind::Temp(_) => self.temp(e.origin),
            ExprKind::TooDeep => self.too_deep(e.origin),
            ExprKind::Missing => Val::unknown(e.origin, Reported::upstream(work::Upstream::Parser)),
            ExprKind::Unary(op, x) => self.unary(e.origin, *op, x),
            ExprKind::Binary(op @ (BinOp::Range | BinOp::RangeIncl), lo, hi) => {
                self.range_value(e.origin, *op, lo, hi)
            }
            ExprKind::Binary(..) => self.binary(e),
            ExprKind::Field(base, f) => self.field_read(e.origin, base, *f),
            ExprKind::OptField(base, f) => self.opt_field(e.origin, base, *f),
            ExprKind::Index(base, ix) => self.index(e.origin, base, ix),
            ExprKind::Coalesce(a, d) => self.coalesce(e.origin, a, d),
            ExprKind::Cast(kind, x, ty) => self.cast(e.origin, *kind, x, *ty),
            ExprKind::Is {
                subject,
                union,
                variant,
            } => self.is_test(e.origin, subject, *union, *variant),
            ExprKind::Template(parts) => self.template(e.origin, parts),
            ExprKind::Spawn(s) => self.spawn_value(s),
            ExprKind::Await(w) => self.await_value(w, e.origin),
            ExprKind::MapOf(base) => self.map_of(e, base),
            ExprKind::SceneMap => self.scene_map(e.origin),
            _ => self.not_yet(e),
        }
    }

    /// The one path for a form a later leaf types (a spawn and an `await`,
    /// the statements leaf's; the `map` forms): a defect, so a test that
    /// reaches it fails, never a silent Unknown.
    #[inline(never)]
    fn not_yet(&mut self, e: &Expr<'a>) -> Val {
        let what = match &e.kind {
            ExprKind::Field(..) | ExprKind::OptField(..) | ExprKind::Index(..) => "a member",
            ExprKind::Coalesce(..) => "a coalesce",
            ExprKind::Cast(..) => "a cast",
            ExprKind::Is { .. } => "an is test",
            ExprKind::Call(_) | ExprKind::Builtin(_) => "a call",
            ExprKind::Template(_) => "a template string",
            ExprKind::Tuple(_) | ExprKind::List(_) | ExprKind::Rule { .. } => "a construction",
            ExprKind::Member(_) => "an implicit member",
            ExprKind::Spawn(_) | ExprKind::Await(_) => "a spawn or await",
            ExprKind::MapOf(_) | ExprKind::SceneMap => "a map",
            _ => "a form",
        };
        let why = self.defect(e.origin, format!("not yet elaborated: {what}"));
        Val::unknown(e.origin, why)
    }

    /// A range read as a value: its bounds are judged (operands.rs ▸
    /// range), but a range is only a `for` loop's iterable, which the
    /// statements leaf elaborates, so reaching one here is a defect.
    #[inline(never)]
    fn range_value(&mut self, origin: Origin, op: BinOp, lo: &Expr<'a>, hi: &Expr<'a>) -> Val {
        let _ = self.range(origin, op, lo, hi);
        let why = self.defect(
            origin,
            "not yet elaborated: a range outside a for loop".to_owned(),
        );
        Val::unknown(origin, why)
    }

    /// Records a checker defect at `origin`.
    /// A quiet pass drops it: the loud pass meets the same construct.
    pub fn defect(&mut self, origin: Origin, what: String) -> Reported {
        if !self.quiet {
            self.out.defects.push(Defect { origin, what });
        }
        Reported::issued()
    }

    /// Reports `d`, naming the item, unless the sink is quiet.
    pub fn report(&mut self, d: Diagnostic) -> Reported {
        if !self.quiet {
            let d = if self.label.is_empty() {
                d
            } else {
                d.with_item(self.label.clone())
            };
            let key = format!("{:?}", (&d.code, &d.primary, &d.message, &d.remedy));
            if self.out.seen.insert(key) {
                self.out.diags.push(d);
            }
        }
        Reported::issued()
    }

    /// `code` over `span` with 08's first wording.
    pub fn catalog(&self, code: Code, origin: Origin, args: &[(&str, &str)]) -> Diagnostic {
        Diagnostic::from_catalog(code, self.span(origin.file.0, origin.span), args)
            .expect("08's template, filled with its holes")
    }

    /// As [`Self::catalog`], with 08's second wording.
    pub fn catalog_also(&self, code: Code, origin: Origin, args: &[(&str, &str)]) -> Diagnostic {
        Diagnostic::from_catalog_also(code, self.span(origin.file.0, origin.span), args)
            .expect("08's second template, filled with its holes")
    }

    pub fn span(&self, file: u32, s: Span) -> ldh_diag::Span {
        self.files[file as usize].span(s.start as usize, s.end as usize)
    }

    /// The source text at `origin`, trimmed.
    pub fn text(&self, origin: Origin) -> &'a str {
        let src = self.files[origin.file.0 as usize].source();
        src[origin.span.start as usize..origin.span.end as usize].trim()
    }

    /// Records `work` as the type of the CST node at `origin`.
    pub fn record(&mut self, origin: Origin, work: &Work) {
        if self.quiet {
            return;
        }
        if let Some(key) = origin.cst_key() {
            let ty = match work {
                Work::Known(t) => self.decls.old(t),
                Work::IntLit(v) => Ty::IntLit(*v),
                Work::FixedLit => Ty::FixedLit,
                // An `if` of literals is recorded again once its context
                // types it (if_expr.rs ▸ fit_pending).
                Work::NoneLit | Work::LiteralIf | Work::Unknown => Ty::Unknown,
            };
            self.out.expr_types.insert(key, ty);
        }
    }

    /// Records the resolution of the name at `origin`.
    pub fn resolved(&mut self, origin: Origin, res: Res) {
        if self.quiet {
            return;
        }
        if let (Some(key), Some(entry)) = (origin.cst_key(), res.entry()) {
            self.out.resolutions.insert(key, entry);
        }
    }

    /// D-NESTING-TOO-DEEP at an expression past the desugarer's depth
    /// limit, once per item, as ldh-syntax reports its own limits (02 ▸
    /// Nesting limits; rulings ▸ Forty-ninth round 16, question 292): an
    /// expression nested deeper is not typed, so it is refused rather than
    /// passed unchecked.
    #[inline(never)]
    fn too_deep(&mut self, origin: Origin) -> Val {
        if self.too_deep_reported {
            return Val::unknown(origin, Reported::issued());
        }
        // A quiet pass drops the diagnostic, so it marks nothing reported
        // (review rv44): the loud pass after it reports it.
        self.too_deep_reported = !self.quiet;
        let rest = &self.files[origin.file.0 as usize].source()[origin.span.start as usize..];
        let ident = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let len = if ident > 0 {
            ident
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        let at = Origin {
            span: Span {
                start: origin.span.start,
                end: origin.span.start + len as u32,
            },
            ..origin
        };
        let limit = crate::expr::MAX_EXPR_DEPTH.to_string();
        let d = self.catalog(
            Code::NestingTooDeep,
            at,
            &[("found", &rest[..len]), ("limit", &limit)],
        );
        let why = self.report(d);
        Val::unknown(origin, why)
    }
}
