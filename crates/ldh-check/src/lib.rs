//! Resolution, types, effects (writes, reads, waits) and CFG checks, producing
//! the typed AST and diagnostics.
//!
//! [`check`] takes a program's parsed files and gives a [`CheckedProgram`]
//! (the declarations, the type of every expression, what every name
//! resolves to) and the diagnostics of name resolution and the type system
//! of design part 03, then annotates the same program with every body's
//! effect facts (writes, reads, waits; [`EffectFacts`]) and gives the
//! diagnostics of the rules that read them and of the CFG checks.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

use ldh_diag::Diagnostic;
use ldh_syntax::Parse;
use scene_current::ActorUse;

mod arg_binding;
mod array_members;
mod array_rule;
mod array_types;
mod asset_names;
mod beside_unknown;
mod binary;
mod builtins;
mod call_facts;
mod canvas_size;
mod chained_write;
mod check_sources;
mod complement;
mod components;
mod conditions;
mod const_cycles;
mod const_let;
mod const_values;
mod constant_ops;
#[doc(hidden)]
pub mod core_lang;
mod counts;
mod cut_waits;
mod dead_kinds;
mod decl_calls;
mod decl_checks;
mod decl_items;
mod declared_twice;
mod default_cycles;
mod deletion;
mod early_exit;
mod effects;
mod empty_index;
mod events;
mod every_zero;
mod exclusivity;
mod expr;
mod font_glyphs;
mod global_writes;
mod glyph_values;
mod glyphs;
mod held;
mod holds_itself;
mod holds_text;
mod holes;
mod implicit;
mod imports;
mod inout_suggestion;
pub mod insertion;
mod kill_self;
mod legend_kinds;
mod literal_locals;
mod literal_scan;
mod looks;
mod loop_exits;
mod map_types;
mod match_rules;
mod mismatch;
mod mixed_types;
mod narrowing;
mod nearest;
mod never_none_if;
pub mod nfc;
mod no_return;
mod none_operand;
mod operand_ifs;
mod optional_chain;
mod optional_conds;
mod optional_flow;
mod optional_judge;
mod optional_loops;
mod optional_place;
mod optional_remedy;
mod owners;
mod palette_colors;
mod palette_labels;
mod palette_names;
mod palette_shape;
mod part_shifts;
mod parts;
mod parts_shared;
mod pattern_rules;
mod patterns;
mod payload_rules;
mod pool_param;
mod program;
mod raster;
mod recycle;
mod renames;
mod ring_method;
mod sav_absolute;
mod save_ram;
mod save_slots;
mod saved_tags;
mod scene_current;
mod shade_pins;
mod shown_params;
mod single_kind;
mod song_symbols;
mod sources;
mod sprites_cycle;
mod start_order;
mod start_reach;
mod start_walk;
mod std_modules;
mod stored_template_holes;
mod stored_templates;
mod strings;
mod strip_sizes;
mod symbols;
mod syntax_suggestions;
mod table_types;
mod task_copy;
mod template_walk;
mod test_seed_zero;
mod test_seeds;
mod text_overflows;
mod tile_handles;
mod tiles;
mod title;
pub mod ty;
mod type_size;
mod typed_index;
mod unwrap_rebind;
mod unwrapped_chain;
mod use_scope;
mod vector_arith;
mod voices;
mod wait_counts;
mod wait_forms;
mod write;

pub use check_sources::{
    CheckOptions, DEFAULT_TARGET, GameCheck, ParsedGame, SourceFile, SourcesReport, TargetError,
    check_sources, parse_game,
};
pub use effects::{Device, EffectFacts, Effects, Target, Waits};
pub use font_glyphs::missing_glyphs;
pub use program::{CheckedProgram, NodeKey, Resolution};
pub use sources::{
    DirId, Entry, EntryKind, ListError, Listing, SOURCE_EXTENSION, file_name, is_source_name,
    name_under, source_files, source_siblings,
};
pub use std_modules::{StdModule, std_module};
pub use strip_sizes::strip_size_faults;
pub use symbols::{CallableSig, Def, FieldSig, KindSig, Symbols, VariantSig};

/// The result of checking a program: the typed program and its diagnostics,
/// in file order, then source order.
pub struct Checked<'a> {
    pub program: CheckedProgram<'a>,
    pub diagnostics: Vec<Diagnostic>,
    /// The typed AST (design part 12 ▸ The typed AST), for every program:
    /// an Error node wherever typing failed. Its `verdict` says whether the
    /// checker accepted the program; only an accepted tree is run.
    pub typed: ldh_ir::ast::Program,
}

impl Checked<'_> {
    /// The typed AST, when the checker accepted the program: what an
    /// executor may run.
    pub fn runnable(&self) -> Option<&ldh_ir::ast::Program> {
        self.typed.runnable().then_some(&self.typed)
    }
}

/// The rules on top-level declarations that read the checked program:
/// D-LET-NOT-CONSTANT and the calls in a top-level template's holes
/// (const_let.rs), a proc call in a default, a top-level `var` or a band
/// (decl_calls.rs), a `var` read before it starts (start_order.rs), a
/// cycle of top-level `let`s (const_cycles.rs), a call cycle through a
/// default (default_cycles.rs), a name
/// both declared and imported (imports.rs), a
/// top-level name declared twice (declared_twice.rs), `tile_at` through a
/// handle of two tilesets (tile_handles.rs), a stored template's holes
/// (stored_templates.rs), a scene's field named by an actor that can be
/// live in another scene (scene_current.rs), a field reached through an
/// unnarrowed optional reference (optional_flow.rs), a statement that
/// waits in a `cut` body (cut_waits.rs), and the checks of
/// declarations alone (decl_checks.rs).
/// Out of line: each temporary in `check`'s own frame sits under every
/// pass's recursion (project/gotchas.md).
#[inline(never)]
fn top_level_checks(program: &CheckedProgram<'_>) -> (Vec<Diagnostic>, Vec<ActorUse>) {
    let defaults = start_reach::Defaults::collect(program);
    let shown = shown_params::ShownParams::new(program);
    let writes = global_writes::Writes::collect(program, &defaults, &shown);
    let reach = start_walk::Reach::collect(program, &defaults, &shown, &writes);
    let mut out = const_let::check(program, &defaults, &shown);
    out.extend(decl_calls::check(program, &defaults, &reach));
    out.extend(start_order::check(program, &reach));
    out.extend(const_cycles::check(program, &defaults));
    out.extend(default_cycles::check(program, &defaults));
    out.extend(imports::declared_and_imported(
        program.files,
        &program.symbols,
    ));
    out.extend(declared_twice::declared_twice(program.files));
    out.extend(asset_names::animtiles(program.files));
    out.extend(palette_colors::palette_colors(
        program.files,
        &program.symbols,
    ));
    out.extend(palette_names::check(program));
    out.extend(palette_shape::check(program.files));
    out.extend(shade_pins::check(program.files, &program.symbols));
    out.extend(tile_handles::check(program));
    out.extend(stored_templates::check(program));
    let (scene_fields, actor_uses) = scene_current::check(program, &defaults, &shown, &writes);
    out.extend(scene_fields);
    out.extend(single_kind::check(program));
    out.extend(optional_flow::check(program));
    out.extend(every_zero::check(program.files));
    out.extend(loop_exits::check(program.files));
    out.extend(cut_waits::check(program.files));
    out.extend(decl_checks::check(program));
    out.extend(array_rule::check(program));
    (out, actor_uses)
}

/// The warnings only a whole game can have, which the game check
/// ([`ParsedGame::check`]) adds to [`check`]'s: W-KIND-NEVER-SPAWNED for a
/// kind no scene spawns (dead_kinds.rs). None for a refused program.
pub fn game_warnings(checked: &Checked<'_>) -> Vec<Diagnostic> {
    dead_kinds::check(checked)
}

/// Resolves and types the program `files` make up (already parsed; their
/// syntax errors are theirs to report).
pub fn check(files: &[Parse]) -> Checked<'_> {
    let symbols = Symbols::collect(files);
    let tables = side_tables(files, &symbols);
    let mut program = CheckedProgram {
        files,
        symbols,
        expr_types: tables.expr_types,
        resolutions: tables.resolutions,
        narrowed_links: tables.narrowed_links,
        exclusive_calls: Default::default(),
        optional_passed: tables.optional_passed,
        effects: EffectFacts::default(),
        voice_callables: Default::default(),
    };
    // Before the effect pass, which skips a call refused here.
    let calls = call_facts::check(&program);
    program.exclusive_calls = calls.refused;
    program.voice_callables = calls.plays;
    let (effects, effect_diags) = effects::analyze(&program);
    program.effects = effects;
    let mut diagnostics = calls.diags;
    diagnostics.extend(effect_diags);
    let (top_level, actor_uses) = top_level_checks(&program);
    diagnostics.extend(top_level);
    diagnostics.extend(counts::check(files));
    // A field after a handler or the script (02 ▸ owner bodies), the rule
    // `ldh fmt` refuses a file by too.
    diagnostics.extend(files.iter().flat_map(ldh_syntax::member_order));
    diagnostics.extend(strings::check(files));
    diagnostics.extend(voices::check(
        &program,
        calls.first_voice_call.map(|(_, d)| d),
    ));
    diagnostics.extend(raster::check(&program));
    // Each module used once, however many files name it (std_modules.rs).
    let mut used: Vec<&StdModule> = program.symbols.modules.values().copied().collect();
    used.sort_by_key(|m| m.module);
    used.dedup_by_key(|m| m.module);
    for m in used {
        diagnostics.extend(m.diagnostics.iter().cloned());
    }
    finish(program, diagnostics, actor_uses)
}

/// The side tables the CST passes read, from the Core resolver
/// and the elaborator (core_lang::tables). Out of line, off `check`'s
/// frame.
#[inline(never)]
fn side_tables<'a>(files: &'a [Parse], symbols: &Symbols<'a>) -> core_lang::Tables {
    core_lang::tables(files, symbols)
}

/// The checked program, its diagnostics sorted, and its typed AST. Out of
/// line: `check`'s own frame sits under every pass's recursion, so the
/// typed AST's temporaries live here (project/gotchas.md).
#[inline(never)]
fn finish(
    program: CheckedProgram<'_>,
    diagnostics: Vec<Diagnostic>,
    actor_uses: Vec<ActorUse>,
) -> Checked<'_> {
    let (typed, mut diagnostics) = core_typing(&program, diagnostics, actor_uses);
    diagnostics.sort_by(|a, b| {
        (&a.primary.file, a.primary.start).cmp(&(&b.primary.file, b.primary.start))
    });
    diagnostics.dedup();
    // Before one_fix_per_use strips a `use` fix from every naming but a
    // file's first: a naming with that fix takes no nearest name (rv260 F1).
    nearest::nearest_suggestions(program.files, &mut diagnostics);
    nearest::one_fix_per_use(&mut diagnostics);
    never_none_if::attach(program.files, &mut diagnostics);
    Checked {
        program,
        diagnostics,
        typed,
    }
}

/// The elaborator's part (design part 12): the typed AST, with its
/// verdict, and the diagnostics the elaborator owns (owners.rs), for every
/// program. Out of line, so nothing here sits in `check`'s frame
/// (project/gotchas.md).
#[inline(never)]
fn core_typing(
    program: &CheckedProgram<'_>,
    mut diagnostics: Vec<Diagnostic>,
    actor_uses: Vec<ActorUse>,
) -> (ldh_ir::ast::Program, Vec<Diagnostic>) {
    let error = |d: &Diagnostic| d.severity == ldh_diag::Severity::Error;
    let today = core_lang::Today {
        old_clean: !diagnostics.iter().any(error),
        effects: &program.effects,
    };
    let e = core_lang::elaborate(program.files, &program.symbols, today);
    diagnostics.extend(held_checks(program, &e.program, actor_uses));
    // A report another error causes is that error's alone, before the
    // merge drops any.
    let elab: [&[Diagnostic]; 4] = [&e.diags, &e.earlier, &e.sole, &e.kept];
    no_return::beside_other_errors(program.files, &mut diagnostics, &elab);
    beside_unknown::impure_writes(&mut diagnostics, &elab);
    let mut diagnostics = owners::merge(diagnostics, e.diags, e.earlier, e.sole, e.kept);
    chained_write::suggest(program.files, &mut diagnostics);
    chained_write::spawn_else(program.files, &mut diagnostics);
    chained_write::pooled_kind(program.files, &program.symbols, &mut diagnostics);
    unwrap_rebind::suggest(program.files, &mut diagnostics);
    // On the typed AST, which alone holds every saved var's type.
    diagnostics.extend(saved_tags::check(program, &e.program));
    diagnostics.extend(save_slots::check(program, &e.program));
    diagnostics.extend(canvas_size::check(program, &e.program));
    diagnostics.extend(palette_labels::check(program, &e.program));
    diagnostics.extend(song_symbols::check(program, &e.program));
    diagnostics.extend(text_overflows::check(program, &e.program));
    let syntax = program.files.iter().any(|f| !f.errors().is_empty());
    if e.failed && !syntax && !diagnostics.iter().any(error) {
        diagnostics.extend(checker_gaps(program.files, e.defects));
    }
    let mut typed = e.program;
    typed.verdict = if e.failed || syntax || diagnostics.iter().any(error) {
        ldh_ir::ast::Verdict::Refused
    } else {
        ldh_ir::ast::Verdict::Accepted
    };
    (typed, diagnostics)
}

/// The rules that read what each scene can hold (held.rs, ldh-ir
/// spawns.rs's walk over the typed AST): D-SCENE-NOT-CURRENT for an
/// actor's uses `actor_uses` (scene_current.rs), the sprite cycle's rules
/// (sprites_cycle.rs) and W-PARTS-SHARED (parts_shared.rs). They join the
/// CST passes' diagnostics, which the elaborator's are merged with. Out of
/// line, off `core_typing`'s frame.
#[inline(never)]
fn held_checks(
    program: &CheckedProgram<'_>,
    typed: &ldh_ir::ast::Program,
    actor_uses: Vec<ActorUse>,
) -> Vec<Diagnostic> {
    let held = held::Held::new(typed);
    let mut out = scene_current::actors(&held, actor_uses);
    out.extend(sprites_cycle::check(program, &held));
    out.extend(parts_shared::check(program, &held));
    out
}

/// D-CHECKER-GAP for each checker defect `defects` (08 Revision 153): a
/// program the elaborator could not finish, which nothing else refuses,
/// is refused naming the form it cannot build yet (fail closed: never
/// accepted with a tree that holds an Error).
fn checker_gaps(files: &[Parse], defects: Vec<(ldh_diag::Span, String)>) -> Vec<Diagnostic> {
    let gap = |at: ldh_diag::Span, what: &str| {
        let what = what.strip_prefix("not yet elaborated: ").unwrap_or(what);
        Diagnostic::from_catalog(ldh_diag::Code::CheckerGap, at, &[("what", what)])
            .expect("08's template, filled with its holes")
    };
    if defects.is_empty() {
        // Refused with no defect named: elab/program.rs records one for a
        // part dropped with no diagnostic, so this is a guard only.
        return files
            .first()
            .map(|f| gap(f.span(0, 0), "a part of this program"))
            .into_iter()
            .collect();
    }
    defects
        .iter()
        .map(|(at, what)| gap(at.clone(), what))
        .collect()
}
