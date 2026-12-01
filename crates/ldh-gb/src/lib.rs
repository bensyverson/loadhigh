//! Turns LIR into RGBDS assembly text by project/design/patterns.md's rows (design
//! part 06 ▸ Stages 5), with the hardware layer's assembly as an embedded
//! file (`runtime.asm`). Every SECTION is named `file:line:owner` for its
//! source, so a linker message, which names a section and no line, maps
//! back to the `.ldh` line ([`section_source`]); nothing is placed in
//! `$0000–$00FF` but the vectors, and every block label, each a possible
//! resume, is asserted to be at `$0100` or above.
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

mod anims;
mod animtiles;
mod arith;
mod arrays;
mod asm;
mod bank_plan;
mod banks;
mod bg_pal;
mod block_copy;
mod budget;
mod calls;
mod camera;
mod canvases;
mod cartridge;
mod chain;
mod code;
mod cond;
mod copy_runs;
mod cut_timers;
mod cuts;
mod dispatch;
mod fade;
mod fill;
mod flow;
mod fonts;
mod for_pool;
mod hlargs;
mod hud;
pub mod hugedriver;
mod jumps;
mod kernel_words;
mod lifecycle;
mod map_data;
mod map_settile;
mod maps;
mod math32;
pub mod music;
mod pictures;
mod raster;
mod raster_pieces;
mod raster_show;
#[doc(hidden)]
pub mod sm83;

mod parts;
mod peep;
mod plan_cost;
mod points;
mod races;
mod rand_spans;
mod rand_streams;
mod recycle;
mod rings;
mod rom0;
mod scene_start;
mod seamless;

mod saves;
mod shadows;
mod slots;
mod sound;
mod sprites;
mod starve;
mod stream;
mod switches;
mod targets;
mod text;
mod text_store;
mod text_waits;
mod tile_scopes;
mod tilesets;
mod track;
mod var_waits;
mod walk;
mod walk_track;
mod wide;
mod wram;

use std::fmt;

use ldh_ir::lir::{Program, Raise, ScriptOwner, Song};

use crate::asm::{Asm, hex};

pub use bank_plan::{plan as plan_banks, rom0_padding};
pub use banks::{
    BANK_BYTES, BankPlan, Banked, MAX_BANK, Place, RomOverflow, TRAMPOLINE_BYTES, Unit,
    script_scenes, section_sizes,
};
/// The banked build's call-site switches and the runner that sets them on
/// this thread, for tests and measurement.
#[doc(hidden)]
pub use banks::{Switches as BankSwitches, with_switches as banks_with};
pub use budget::{
    BankUse, BudgetClass, ClassBytes, MapUse, RamUse, budget_class, layout_banks, map_summary,
    map_use,
};
pub use cartridge::{RomClass, RomUse, rom_class, rom_use};
pub use rom0::{
    BANK1, FIXED_BYTES, ROM0_BYTES, Rom0Overflow, Rom0Size, flat_measuring_asm, measuring_asm,
    rom_bytes_used, rom0_overflow, rom0_size,
};
pub use switches::{
    FAR_COPY_BYTE_M, FAR_COPY_M, FAR_READ_BYTE_M, FAR_READ_M, MAP_INLINE_M, MAP_READ_M,
    MAP_STREAM_M, NEAR_READ_BYTE_M, SCENE_BANK_M, Switch, SwitchSite, TRAMPOLINE_M, switch_sites,
};
pub use wram::{WramSymbol, WramSymbols, wram_symbols};

/// The hardware layer, ported from the spikes' runtime includes.
const RUNTIME: &str = include_str!("runtime.asm");

/// The write queue's visible lane, appended to the hardware layer in a
/// program that writes (text.rs).
const QUEUE: &str = include_str!("queue.asm");

/// Phase 6's shadow OAM build and the OAM DMA, appended after the write
/// queue's layer in a program that draws sprites (sprites.rs).
const SPRITES: &str = include_str!("sprites.asm");

/// Why a program has no assembly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitError {
    /// A construct patterns.md has no row for: a table defect to report,
    /// never lowered by improvisation (stage 4 plan ▸ What binds).
    NoRow(String),
    /// LIR that breaks its own invariants: a lowering defect.
    Lir(String),
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmitError::NoRow(what) => write!(f, "no pattern-table row for {what}"),
            EmitError::Lir(what) => write!(f, "malformed LIR: {what}"),
        }
    }
}

impl std::error::Error for EmitError {}

/// The bytes of `hT0` (runtime.asm), LIR's `Tmp` 0 to 7.
pub(crate) const TEMP_BYTES: u8 = ldh_ir::lir::TEMP_BYTES;

/// Refuses a temporary any byte of which is past `hT7`: the lowering
/// moves those into a spill area (ldh-lower spills.rs), so one here is a
/// lowering defect, never an address past the eight bytes of `hT0`
/// (review rv148: code lowered outside the spills' reach).
fn temporaries_fit(p: &Program) -> Result<(), EmitError> {
    let blocks = (p.scripts.iter().map(|s| (&s.name, &s.blocks)))
        .chain(p.routines.iter().map(|r| (&r.name, &r.blocks)));
    for (name, blocks) in blocks {
        for b in blocks {
            let mut past = None;
            b.operands(&mut |o| {
                if let ldh_ir::lir::Operand::Tmp { index, ty } = *o
                    && u16::from(index) + ty.bytes() as u16 > u16::from(TEMP_BYTES)
                {
                    past.get_or_insert((index, ty));
                }
            });
            if let Some((index, ty)) = past {
                return Err(EmitError::Lir(format!(
                    "{name}: temporary {index} ({}) is past hT7, unspilled",
                    ty.name()
                )));
            }
        }
    }
    Ok(())
}

/// A block's label: script `sid`, block `bid`.
pub(crate) fn label(sid: usize, bid: usize) -> String {
    format!("S{sid}_B{bid}")
}

/// Scene `si`'s dispatch of event `e` (K8's `e_dispatch_<scene>`).
pub(crate) fn dispatch_label(si: usize, e: usize) -> String {
    format!("D{si}_E{e}")
}

/// The source a section was named for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSource {
    pub file: String,
    pub line: u32,
    pub owner: String,
}

/// The source of the first section `message` names, read from its
/// `"file:line:owner"` name; None when it names none of ours.
pub fn section_source(message: &str) -> Option<SectionSource> {
    message.split('"').skip(1).step_by(2).find_map(|name| {
        let name = name.split('#').next()?;
        let mut parts = name.splitn(3, ':');
        let file = parts.next()?;
        let line = parts.next()?.parse().ok()?;
        let owner = parts.next()?;
        (!file.is_empty()).then(|| SectionSource {
            file: file.to_owned(),
            line,
            owner: owner.to_owned(),
        })
    })
}

/// flow.rs's `a_use`, `f_use` and `branches` of one line, for the typed
/// table's test (sm83).
#[doc(hidden)]
pub use flow::probe as flow_probe;

/// The register tracker (track.rs) over hand-written code, for its tests:
/// only sections in the scripts' bank are rewritten.
#[doc(hidden)]
pub use track::run as track_code;

/// [`track_code`] where the rest of the program's text is `others`, which
/// may name the code's labels.
#[doc(hidden)]
pub use track::run_in as track_code_in;

/// The register tracker's census of the labels it passes, with its meet
/// on or off (track/meet.rs; leaf Im7MIu), for the experiment's counting
/// tool (crates/ldh/examples/track_census.rs) and tests.
#[doc(hidden)]
pub use track::{CensusRow, census as track_census};

/// The register tracker's switches (track.rs ▸ Switches), set for a
/// closure on this thread, for tests, measurement and the differential
/// fuzzer's driver (crates/ldh/examples/track_probe.rs).
#[doc(hidden)]
pub use track::{Switches as TrackSwitches, with_switches as track_with};

/// The jump rewrites (jumps.rs: layout, threading and `jr`) over
/// hand-written code, for their tests and the differential fuzzer's
/// driver: only sections in the scripts' bank are rewritten, under the
/// switches [`track_with`] sets.
#[doc(hidden)]
pub use jumps::run as jumps_code;

/// The sections the register tracker solved without loops because it
/// found no fixpoint with them (track/walk.rs), for the test that no
/// example game falls back.
#[doc(hidden)]
pub use track::fallbacks as track_fallbacks;

/// The LIR block labels from which the rows' code reads `B` or `C` before
/// writing it (track/contract.rs), for the corpus test of the contract
/// step 4.6b's liveness assumes.
#[doc(hidden)]
pub use track::label_reads as track_label_reads;

/// The run of copies a block's ops start with that ldh-gb emits as one
/// loop, as (ops, bytes) (copy_runs.rs), for its tests.
#[doc(hidden)]
pub use copy_runs::run as copy_run;

/// The program's assembly: one RGBDS source holding its state's labels,
/// the hardware layer and its code, in ROM0 and bank 1, switching no bank
/// (patterns.md Errata 44).
pub fn emit(p: &Program) -> Result<String, EmitError> {
    Ok(emit_with(p, banks::Mode::Off)?.0)
}

/// [`emit`]'s assembly with an `; @op SID BID I` comment before each
/// script and routine op and an `; @term SID BID` before each block's
/// terminator, for measuring a script's bytes by op
/// (crates/ldh/examples/script_bytes.rs). The comments stand between
/// lines the peephole pass would join (the register tracker reads past
/// them), so this code may be a few bytes bigger than [`emit`]'s.
#[doc(hidden)]
pub fn emit_marked(p: &Program) -> Result<String, EmitError> {
    Ok(emit_from(p, banks::Mode::Off, true)?.0)
}

/// The program banked for its measuring build (06 ▸ Banking; patterns.md
/// Errata 100): every movable section in its own section, every floating
/// section in ROMX, every routine called through its trampoline. Its
/// build's `.map` gives [`plan_banks`] each section's size.
pub fn emit_measuring(p: &Program) -> Result<Banked, EmitError> {
    let (asm, units) = emit_with(p, banks::Mode::Measure)?;
    Ok(Banked {
        asm: measuring_asm(&asm),
        units,
    })
}

/// The program banked by `plan`: each scene's start switching its bank in,
/// each routine outside ROM0 called through its trampoline, each constant
/// table read through `FarRead`, each movable section in its place.
pub fn emit_banked(p: &Program, plan: &BankPlan) -> Result<String, EmitError> {
    let (asm, units) = emit_with(p, banks::Mode::Placed(plan.clone()))?;
    Ok(banks::place(&asm, &units, plan))
}

/// The program's assembly as `mode` banks it, and its movable sections.
fn emit_with(p: &Program, mode: banks::Mode) -> Result<(String, Vec<(String, Unit)>), EmitError> {
    emit_from(p, mode, false)
}

/// [`emit_with`], with each op marked when `marks` is set.
fn emit_from(
    p: &Program,
    mode: banks::Mode,
    marks: bool,
) -> Result<(String, Vec<(String, Unit)>), EmitError> {
    temporaries_fit(p)?;
    kernel_words::check(p)?;
    let mut a = Asm::default();
    a.bank = mode;
    a.marks = marks;
    a.crossing = p.crossing.iter().copied().collect();
    let file = p
        .scripts
        .first()
        .map_or_else(|| "game.ldh".to_owned(), |s| lifecycle::origin(s).0);
    a.comment(format!("Emitted by ldh-gb from {file}'s LIR."));
    memory(&mut a, p, &file)?;
    text::constants(&mut a, p)?;
    text_waits::constants(&mut a, p)?;
    sprites::constants(&mut a, p)?;
    maps::constants(&mut a, p)?;
    hud::constants(&mut a, p)?;
    raster::constants(&mut a, p)?;
    if hud::any(p) || raster::any(p) {
        // A STAT schedule's line 0 registers, which a lag frame's VBlank
        // writes again (runtime.asm).
        a.op("DEF FRAME_REGS EQU 1");
    }
    fill::constants(&mut a, p)?;
    pictures::constants(&mut a, p)?;
    if emits_tearing(p) {
        a.op("DEF EMIT_TEAR EQU 1");
    }
    anims::constants(&mut a, p);
    sound::constants(&mut a, p);
    music::constants(&mut a, p);
    cartridge::constants(&mut a, p)?;
    camera::constants(&mut a, p);
    cuts::constants(&mut a, p)?;
    seamless::constants(&mut a, p)?;
    tile_scopes::constants(&mut a, p)?;
    bg_pal::constants(&mut a, p);
    canvases::constants(&mut a, p)?;
    animtiles::constants(&mut a, p)?;
    shadows::constants(&mut a, p)?;
    stream::constants(&mut a, p)?;
    points::constants(&mut a, p);
    saves::constants(&mut a, p)?;
    parts::constants(&mut a, p)?;
    starve::constants(&mut a, p);
    if raster::any(p) {
        // Its macro, which runtime.asm's VBlank expands.
        embed(&mut a, raster::STAGE);
    }
    embed(&mut a, RUNTIME);
    if p.queue.is_some() {
        embed(&mut a, QUEUE);
    }
    if animtiles::any(p) {
        embed(&mut a, animtiles::ANIMTILES);
    }
    if fill::any(p) {
        embed(&mut a, fill::FILL);
    }
    if tilesets::copy_needed(p) {
        embed(&mut a, tilesets::TILE_COPY);
    }
    if scene_start::any(p) {
        embed(&mut a, scene_start::SCENE_START);
    }
    if fonts::any(p) {
        embed(&mut a, fonts::FONTS);
    }
    if fonts::needs_rows(p) {
        embed(&mut a, fonts::ROWS);
    }
    if pictures::any(p) {
        embed(&mut a, pictures::BLIT);
    }
    if text_waits::any(p) {
        embed(&mut a, text_waits::TEXTWAIT);
        if targets::any(p) {
            embed(&mut a, targets::TARGETS);
        }
    }
    if text_waits::types_var(p) {
        embed(&mut a, text_waits::TEXTVAR);
    }
    if hud::any(p) {
        embed(&mut a, hud::HUD);
    }
    if raster::any(p) {
        embed(&mut a, raster::RASTER);
    }
    if p.sprites.is_some() {
        embed(&mut a, SPRITES);
    }
    if stream::stream(p).is_some() {
        embed(&mut a, stream::STREAM);
    }
    if points::any(p) {
        points::embed(&mut a);
    }
    if !p.maps.is_empty() {
        embed(&mut a, maps::MAPS);
    }
    if rings::any(p) {
        embed(&mut a, rings::RINGS);
    }
    saves::embed(&mut a, p, &file);
    parts::embed(&mut a, p);
    if p.camera.is_some() {
        embed(&mut a, camera::CAMERA);
    }
    cuts::layers(&mut a, p, &file);
    seamless::layer(&mut a, p, &file)?;
    tile_scopes::embed(&mut a, p);
    starve::embed(&mut a, p);
    if shadows::any(p) {
        embed(&mut a, shadows::SHADOWS);
    }
    if bg_pal::any(p) {
        embed(&mut a, bg_pal::BG_PAL);
    }
    if canvases::any(p) {
        for file in canvases::CANVAS {
            embed(&mut a, file);
        }
        if canvases::stamps(p) {
            embed(&mut a, canvases::STAMP);
        }
    }
    if sound::timed(p) {
        embed(&mut a, sound::TIMER);
    }
    if text::has_placed(p) {
        embed(&mut a, text::TEXTPLACE);
    }
    if text::has_u16_holes(p) {
        embed(&mut a, text::TEXT16);
    }
    if text::has_fixed_holes(p) {
        embed(&mut a, text::TEXTFIXED);
    }
    if text_store::any(p) {
        embed(&mut a, text_store::STORE);
    }
    let divisions = arith::divisions(p);
    if !divisions.is_empty() {
        embed(&mut a, arith::DIV_WORDS);
    }
    for (d, text) in [
        (arith::Division::U16, arith::DIV_U16),
        (arith::Division::U8, arith::DIV_U8),
        (arith::Division::S16, arith::DIV_S16),
    ] {
        if divisions.contains(&d) {
            embed(&mut a, text);
        }
    }
    if rand_streams::any(p) {
        embed(&mut a, rand_streams::RAND_STREAMS);
    }
    if rand_spans::any(p) {
        embed(&mut a, rand_spans::RAND_SPANS);
    }
    if arith::multiplies(p) {
        embed(&mut a, arith::MUL);
    }
    if math32::wide(p) {
        embed(&mut a, math32::MATH32);
    }
    if a.bank.banked() {
        embed(&mut a, banks::BANKS);
        if block_copy::any(p) {
            embed(&mut a, block_copy::FARCOPY);
        }
        banks::trampolines(&mut a, p, &file);
    }
    let start = a.text.len();
    code(&mut a, p, &file)?;
    let code_text = peep::run(&a.text.split_off(start));
    // The first-pointer-in-HL convention (step 4.7), before the tracker so it
    // sees the moved prologues and the entry spills.
    let code_text = if track::switches().hl_args {
        let facts: Vec<hlargs::Fact> = p
            .routines
            .iter()
            .enumerate()
            .filter_map(|(ri, r)| {
                r.first_ptr.map(|ptr| hlargs::Fact {
                    entry: label(p.scripts.len() + ri, r.entry),
                    far: Some(format!("Far{ri}")),
                    ptr,
                })
            })
            .collect();
        hlargs::run(&code_text, &facts)
    } else {
        code_text
    };
    arrays::data(&mut a, p, &file);
    sound::code(&mut a, p, &file);
    music::code(&mut a, p, &file);
    rings::data(&mut a, p, &file)?;
    saves::data(&mut a, p, &file)?;
    camera::data(&mut a, p, &file);
    stream::data(&mut a, p, &file);
    points::data(&mut a, p, &file)?;
    map_data::data(&mut a, p, &file)?;
    maps::picture(&mut a, p, &file);
    map_settile::settile_table(&mut a, p, &file);
    anims::step(&mut a, p, &file)?;
    text::data(&mut a, p, &file);
    fonts::data(&mut a, p, &file);
    tilesets::data(&mut a, p, &file);
    tile_scopes::data(&mut a, p, &file)?;
    hud::data(&mut a, p, &file);
    raster::data(&mut a, p, &file);

    text_store::data(&mut a, p, &file)?;
    text_waits::data(&mut a, p, &file);
    sprites::data(&mut a, p, &file)?;
    pictures::data(&mut a, p, &file);
    canvases::data(&mut a, p, &file);
    animtiles::data(&mut a, p, &file);
    parts::data(&mut a, p, &file)?;
    sprites::phase6(&mut a, p, &file);
    // The tracker runs last, so that where branches meet it sees every
    // place in the program a label may be named (track/meet.rs).
    let rest = a.text.split_off(start);
    let tracked = track::run_in(&code_text, &[&a.text, &rest]);
    // After the tracker, so that it never meets a `jr` or a moved run
    // (jumps.rs). Each choice reads only its own section's text, which
    // the measuring and placed builds emit alike (Step 4.1's rule).
    let tracked = jumps::run(&tracked);
    a.text.push_str(&tracked);
    a.text.push_str(&rest);
    Ok((a.text, a.units))
}

/// Whether some `emit` is inside an `allow tear` block (Op::Emit's
/// `tear`): `EMIT_TEAR`, which keeps queue.asm's `hEmitTear`.
fn emits_tearing(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, ldh_ir::lir::Op::Emit { tear: true, .. }))
}

/// An embedded asm file, each section's `@LINE@` its line.
pub(crate) fn embed(a: &mut Asm, file: &str) {
    for (n, line) in file.lines().enumerate() {
        a.text
            .push_str(&line.replace("@LINE@", &(n + 1).to_string()));
        a.text.push('\n');
    }
}

/// Where scripts and routines go: bank 1, which MBC5 maps at `$4000` from
/// power-on and a 32 KB cartridge with no MBC always maps, so with no bank
/// switched nothing changes for a call or a resume (patterns.md Errata
/// 44); ROM0 keeps the hardware layer and the generated walks. A banked
/// program emits them here too, so the register tracker reads the same
/// sections, and then moves each to its planned place (banks.rs ▸ place),
/// each scene's walk to its scene's bank (Errata 431).
const SCRIPT_BANK: &str = rom0::BANK1;

/// The first byte of WRAMX: without rgblink's `-w`, WRAM0 is `$C000–$CFFF`
/// and the DMG's second 4 KB is WRAMX bank 1.
pub(crate) const WRAMX: u16 = 0xD000;

/// A WRAM section's type at `at`, which the caller keeps on one side of
/// [`WRAMX`].
pub(crate) fn wram(at: u16) -> String {
    if at < WRAMX {
        format!("WRAM0[{}]", hex(at))
    } else {
        format!("WRAMX[{}], BANK[1]", hex(at))
    }
}

/// The state's labels at LIR's addresses: the program-fixed words in one
/// section, and each union symbol in a piece of one `SECTION UNION`, since
/// the scenes' arms overlay, each split at [`WRAMX`], which a record never
/// crosses (no record crosses a page).
fn memory(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let m = &p.memory;
    if let Some(s) = m
        .symbols
        .iter()
        .find(|s| s.address < WRAMX && s.address + s.bytes > WRAMX)
    {
        return Err(EmitError::Lir(format!("{} crosses {}", s.name, hex(WRAMX))));
    }
    for (bank, low) in [("state", true), ("state hi", false)] {
        let fixed: Vec<_> = m
            .symbols
            .iter()
            .filter(|s| s.address < m.union_start && (s.address < WRAMX) == low)
            .collect();
        let Some(first) = fixed.first() else { continue };
        a.section(file, 1, bank, &wram(first.address));
        let mut at = first.address;
        for s in fixed {
            if s.address > at {
                a.op(format!("ds {}", s.address - at));
            }
            a.label(format!("{}:", s.name));
            a.op(format!("ds {}", s.bytes));
            at = s.address + s.bytes;
        }
    }
    let union_end = m.union_start + m.union_len;
    let hi_start = m.union_start.max(WRAMX);
    for s in m
        .symbols
        .iter()
        .filter(|s| s.address >= m.union_start && s.address < union_end)
    {
        let (name, start) = if s.address < WRAMX {
            ("scene union", m.union_start)
        } else {
            ("scene union hi", hi_start)
        };
        a.union_section(file, 1, name, &wram(start));
        if s.address > start {
            a.op(format!("ds {}", s.address - start));
        }
        a.label(format!("{}:", s.name));
        a.op(format!("ds {}", s.bytes));
    }
    // The hardware layer's bytes past the union (the write queue), each
    // in a section of its own at its address. hUGEDriver's reserve is no
    // label: the driver's own section is pinned there (hugedriver.rs).
    for s in m
        .symbols
        .iter()
        .filter(|s| s.address >= union_end && s.name != Song::DRIVER_WRAM)
    {
        a.section(
            file,
            1,
            &format!("hardware layer {}", s.name),
            &wram(s.address),
        );
        a.label(format!("{}:", s.name));
        a.op(format!("ds {}", s.bytes));
    }
    Ok(())
}

fn code(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let owner_origin = |o: ScriptOwner| {
        p.scripts
            .iter()
            .find(|s| s.owner == o)
            .map_or((file.to_owned(), 1), lifecycle::origin)
    };
    a.section(file, 1, "start-up", "ROM0");
    lifecycle::program_init(a, p)?;
    for (si, s) in p.scenes.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Scene(si));
        // A banked game's walk goes to its scene's bank (Errata 431):
        // `TickScene` enters it only while the scene is current.
        a.unit_section(
            (&f, line, &format!("{} walk", s.name)),
            "ROM0",
            Unit::Walk(si),
        );
        lifecycle::tick(a, p, si);
        walk::scene_walks(a, p, si)?;
        lifecycle::phase4(a, p, si)?;
        a.section(&f, line, &format!("{} dispatch", s.name), "ROM0");
        dispatch::dispatches(a, p, si)?;
        a.section(&f, line, &format!("{} lifecycle", s.name), "ROM0");
        lifecycle::phase5(a, p, si);
        lifecycle::scene_start(a, p, si)?;
    }
    let any_suspends = p.scenes.iter().any(|s| s.suspends);
    let homes = text_waits::homes(p);
    for (k, kind) in p.kinds.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Kind(k));
        a.section(&f, line, &format!("{} walk", kind.name), "ROM0");
        walk::kind_walk(a, p, k)?;
        if any_suspends {
            walk::kind_walk_second(a, p, k)?;
        }
    }
    for (g, group) in p.groups.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Kind(group.kind));
        let name = group.pool.as_deref().unwrap_or(&p.kinds[group.kind].name);
        a.section(&f, line, &format!("{name} spawn"), "ROM0");
        lifecycle::spawn(a, p, g);
        recycle::routine(a, p, g);
    }
    recycle::order_drop(a, p);
    let saves_emitter = p.scenes.iter().any(|s| {
        s.dispatches.iter().any(|d| {
            d.entries.iter().any(|e| {
                matches!(
                    e.raise,
                    Raise::Compare {
                        kind_places: Some(_),
                        ..
                    }
                )
            })
        })
    });
    for (sid, script) in p.scripts.iter().enumerate() {
        let (f, line) = lifecycle::origin(script);
        a.unit_section((&f, line, &script.name), SCRIPT_BANK, Unit::Script(sid));
        let cx = code::ScriptCx {
            p,
            sid,
            name: &script.name,
            entry: script.entry,
            blocks: &script.blocks,
            trail: Some(code::trail_of(p, script)),
            owner_trails: code::owner_trails(p, script),
            saves_emitter,
        };
        code::script(a, &cx)?;
        for bid in 0..script.blocks.len() {
            let l = label(sid, bid);
            a.op(format!(
                "ASSERT {l} >= $0100, \"resume label {l} below $0100\""
            ));
        }
        text_waits::body_data(a, p, &homes, sid);
    }
    for (ri, r) in p.routines.iter().enumerate() {
        let line = r.blocks.get(r.entry).map_or(1, |b| b.line);
        let file = r
            .blocks
            .get(r.entry)
            .map_or(file.to_owned(), |b| b.file.clone());
        a.unit_section((&file, line, &r.name), SCRIPT_BANK, Unit::Routine(ri));
        let cx = code::ScriptCx {
            p,
            sid: p.scripts.len() + ri,
            name: &r.name,
            entry: r.entry,
            blocks: &r.blocks,
            trail: None,
            owner_trails: &[],
            saves_emitter: false,
        };
        code::script(a, &cx)?;
        text_waits::body_data(a, p, &homes, p.scripts.len() + ri);
    }
    let data = std::mem::take(&mut a.data);
    if !data.is_empty() {
        let bytes: usize = data.iter().map(Vec::len).sum();
        if bytes > 256 {
            return Err(EmitError::Lir(format!(
                "{bytes} bytes of constant records, past one ROM page"
            )));
        }
        // One page holds them all, so no record crosses one (K2's
        // `rarg` adds an offset to the low byte alone).
        a.section(file, 1, "constant records", "ROM0, ALIGN[8]");
        for (n, d) in data.iter().enumerate() {
            a.label(format!("K2Data{n}"));
            let list: Vec<String> = d.iter().map(|b| format!("${b:02X}")).collect();
            a.op(format!("db {}", list.join(", ")));
        }
    }
    let tables = std::mem::take(&mut a.slot_tables);
    if !tables.is_empty() {
        a.section(file, 1, "slot tables", "ROM0");
        for (n, d) in tables.iter().enumerate() {
            a.label(format!("K2Slots{n}"));
            let list: Vec<String> = d.iter().map(|b| format!("${b:02X}")).collect();
            a.op(format!("db {}", list.join(", ")));
        }
    }
    // The backend's own words go in HRAM, which no state shares: in WRAM
    // they could meet the state's sections or the stack under $E000, which
    // the lowering keeps clear of state only (06 ▸ Memory layout).
    let counters = std::mem::take(&mut a.counters);
    if !counters.is_empty() || saves_emitter {
        a.section(file, 1, "runtime words", "HRAM");
        for c in counters {
            a.label(c);
            a.op("db");
        }
        if saves_emitter {
            a.label("wEmitter");
            a.op("ds 2");
        }
    }
    Ok(())
}
