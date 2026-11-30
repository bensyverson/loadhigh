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
mod asset_tones;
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
mod callee_rows;
mod calls;
mod canvas_members;
mod cast_refusals;
mod casts;
mod chain_links;
mod chains;
mod choice_width;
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
mod font_rules;
mod forms;
mod game_decl;
pub(crate) use game_decl::{EDITIONS, only_edition};
mod gap_decls;
mod gap_refusals;
mod handlers;
mod hud_overlay;
mod if_expr;
mod infer_locals;
mod item_bodies;
mod legend_args;
mod legend_single;
mod let_clause;
mod let_reassigned;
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
mod rand_bounds;
mod raster_index;
mod report;
mod ring_calls;
mod scene_fields;
mod scene_settings;
mod sfx_voice;
mod shape_refusals;
mod side_tables;
mod sink;
mod spawns;
mod sprite_parts;
mod stamp_sprite;
mod state;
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
mod writes;

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{Origin, Type};
use ldh_syntax::Parse;
use ldh_syntax::ast::BinOp;

use super::resolve::Res;
use super::tree::{Expr, ExprKind};

pub(crate) use decls::Decls;
pub(crate) use want::{Site, Want};
pub(crate) use work::{Lit, Reported, Val, Work};

pub use state::Region;
pub(crate) use state::{Defect, Frame, Names, Output};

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
    /// W-TEXT-WRAPS of a callable's or an actor's texts, each with its
    /// text and item, held until the boxes that run it are known
    /// (callee_rows.rs).
    pub held_wraps: Vec<(Origin, String, ldh_diag::Diagnostic)>,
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
    /// The font the manifest's `font:` names, found on the first text
    /// that asks (font_rules.rs ▸ game_font).
    pub game_font: std::cell::OnceCell<Option<&'a str>>,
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
            held_wraps: Vec::new(),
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
            game_font: std::cell::OnceCell::new(),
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
}
