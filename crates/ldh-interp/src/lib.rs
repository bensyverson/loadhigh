//! The typed-AST interpreter: scheduler, memory model, debug checks,
//! framebuffer and test runner.
//!
//! [`trace`] runs a checked program ([`ldh_check::Checked`], its typed AST
//! with it: design part 12 ▸ The typed AST) tick by tick for a case's
//! [`ldh_ir::Input`] and gives one [`ldh_ir::TraceRecord`] per tick;
//! [`Interp`] runs it a tick at a time. It runs only a program `ldh check`
//! accepts: a refused one's typed AST may hold Error nodes ([`REFUSED`]). It runs the tick of design
//! part 04 ▸ 3; a debug check (04 ▸ 6) or a construct not built yet stops
//! the run with a typed [`RunError`], never a panic.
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

mod animtiles;
mod arith;
mod array_rule;
mod art;
mod assets;
mod blit;
mod builtin_font;
mod builtins;
mod call;
mod canvas;
mod cell_art;
mod chain;
mod change;
mod check_game;
mod clear;
mod companion;
mod const_check;
mod consts;
mod control;
mod cut;
mod cycle;
mod depth;
mod dir_vec;
mod draw;
mod edits;
mod effects;
mod error;
mod eval;
mod exec;
mod forms;
mod frame;
mod harness;
mod harness_show;
mod legend;
mod lifecycle;
mod matching;
mod memory;
mod menu;
mod model;
mod music;
mod oam;
mod observe;
mod parts;
mod place;
mod queue;
mod race;
mod raster;
mod replaced;
mod report;
mod ring;
mod rom_reads;
mod save;
mod say;
mod scheduler;
mod screen;
mod session;
mod sets;
mod share;
mod snapshot;
mod sound;
mod start;
mod starve;
mod stmts;
mod stream;
mod stream_lines;
mod table;
mod task;
mod test_run;
mod text;
mod text_copies;
mod text_format;
mod text_store;
mod trace;
mod trail;
mod value;
mod vartype;
mod view;
mod waits;
mod warn;
mod wlog;

pub use art::{Art, ConvertedImage, FrameObject};
pub use cell_art::cell_tile;
pub use change::Placement;
pub use check_game::{check_game, check_parsed};
pub use companion::{Cmp, Companion, LineRead, Measure, Observation, RomOutcome};
pub use const_check::{constant_faults, constant_faults_within};
pub use cycle::Cycle;
pub use error::{
    CHECKER_DEFECTS, DebugCheck, Limit, NO_RETURN, OPTIONAL_VALUE, OverflowOp, REFUSED, RunError,
    SavProblem, Unsupported,
};
pub use exec::STEPS_PER_TICK;
pub use frame::Framebuffer;
pub use music::MusicEvent;
pub use oam::Object;
pub use raster::Bands;
pub use rom_reads::rom_refusal;
pub use screen::Cell;
pub use session::{
    Control, DEFAULT_LOGIC_TICKS, Keys, RunEnd, RunOptions, Session, Verdict, drive, key_changes,
    play, play_placed, refuse_opposing, run_verdict,
};
pub use test_run::{
    Located, NoFiles, SavFiles, TestCounts, TestFailure, TestOptions, TestOutcome, TestReport,
    TestRun, TestStatus, TestsError, run_tests, run_tests_on, run_tests_placed,
};
pub use value::MISTYPED;
pub use wlog::TraceShape;

use ldh_check::Checked;
use ldh_ir::{Button, Input, Poke, TraceRecord};

use ldh_tables::RandStream;

use crate::exec::Exec;
use crate::memory::{Buttons, OwnerId, World};
use crate::model::Model;

/// A program running: its tables and its state between ticks.
pub struct Interp<'a> {
    model: Model<'a>,
    world: World<'a>,
}

impl<'a> Interp<'a> {
    /// The program at power-on: `var`s at their initializers, the start
    /// scene about to run its first tick (04 ▸ Semantics the draft didn't
    /// cover).
    pub fn new(checked: &'a Checked<'a>) -> Result<Self, RunError> {
        Interp::start(checked, &RunOptions::default())
    }

    /// The program at power-on as `options` start it: in its scene, with
    /// its seed and under its step budget.
    pub fn start(checked: &'a Checked<'a>, options: &RunOptions) -> Result<Self, RunError> {
        Interp::ready(checked, options)?.power_on()
    }

    /// The program's tables and its world before power-on: the start
    /// scene picked and the streams seeded, no `var` set and no scene
    /// field started. Its errors come before anything runs.
    pub(crate) fn ready(checked: &'a Checked<'a>, options: &RunOptions) -> Result<Self, RunError> {
        let typed = checked
            .runnable()
            .ok_or_else(|| Unsupported::new(REFUSED, ""))?;
        // Before the model, whose storage walks recurse as deep as a type.
        depth::check_nesting(typed)?;
        let model = Model::new(&checked.program, typed)?;
        let start = match &options.scene {
            None => model.start,
            Some(name) => model
                .scenes
                .iter()
                .position(|s| s.name == name.as_str())
                .ok_or_else(|| RunError::UnknownScene {
                    given: name.clone(),
                    scenes: scene_names(&model),
                })?,
        };
        let default = options.rand_seed.map_or(RandStream::DEFAULT, |s| {
            RandStream::new(s.get()).expect("a nonzero seed")
        });
        let mut rng = vec![default];
        for r in &model.rngs {
            let s = RandStream::new(r.seed)
                .map_err(|_| Unsupported::new("an rng seeded 0 (D-RNG-SEED-ZERO)", r.name))?;
            rng.push(s);
        }
        let mut world = blank_world(&model, start, rng, options.step_budget);
        world.sram = save::Battery::given(
            options.battery.clone(),
            options.save_glyphs.clone(),
            (typed.game.as_ref())
                .and_then(|g| g.sram)
                .unwrap_or(ldh_ir::sav::BANK),
        );
        Ok(Interp { model, world })
    }

    /// Power-on: every top-level constant computed, in declaration order
    /// (consts.rs; the first fault stops the run, read or not: question
    /// 351, unless it is the interpreter's own gap, which stops the run
    /// only when a read reaches it: review rv125 F2), then every `var` at
    /// its initializer, or with none at its type's defaults (start.rs),
    /// then the start scene's fields; a debug check here is tick 0's (04 ▸
    /// Semantics the draft didn't cover).
    pub(crate) fn power_on(self) -> Result<Self, RunError> {
        let Interp { model, mut world } = self;
        let start = world.scene_index;
        if let Some((_, f)) = consts::every_constant(&model, &mut world)
            .into_iter()
            .find(|(_, f)| !consts::is_gap(f))
        {
            return Err(f.at_tick(0));
        }
        for v in &model.vars {
            let value = Exec {
                model: &model,
                world: &mut world,
                owner: OwnerId::Scene,
                label: None,
                running: crate::exec::Running::Trail,
                tear: crate::trail::Opted::default(),
            }
            .start_of(v)
            .map_err(|f| f.at_tick(0))?;
            world.vars.push(value);
        }
        lifecycle::start_scene(&model, &mut world, start)
            .and_then(|()| sound::scene_start(&model, &mut world, None, false))
            .map_err(|f| f.at_tick(0))?;
        // Tick 0 runs with the display off, as a `goto`'s new scene does.
        world.flush_through = Some(0);
        screen::cut_draw(&model, &mut world);
        Ok(Interp { model, world })
    }

    /// The save memory's bytes, the `.sav` image (05 ▸ Save/SRAM): None
    /// until a save writes it, or when the run was given no battery.
    pub fn battery(&self) -> Option<&[u8]> {
        self.world
            .sram
            .image
            .as_ref()
            .map(ldh_ir::sav::Image::bytes)
    }

    /// Runs one tick with `held` the buttons held: phases 1 to 6 (04 ▸ 3).
    pub fn tick(&mut self, held: &[Button]) -> Result<(), RunError> {
        let tick = self.world.ticks;
        self.world.steps = 0;
        self.world.wlog.clear();
        self.world.played.clear();
        self.world.music_events.clear();
        self.world.cur = None;
        // A cut's body runs between ticks; its suspension lifts in phase 3
        // (cut.rs).
        cut::between(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        // A stream that has starved takes a frame before the tick.
        starve::force(&self.model, &mut self.world);
        // Phase 1: the latch, opposing directions masked.
        self.world.prev = self.world.held;
        self.world.held = Buttons::latch(held);
        scheduler::logic(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        lifecycle::phase5(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        // Phase 6: the animation step and `sprites cycle`'s order, then the
        // tick's group closes and one drain runs (04 ▸ 3, 04 §7); drawing
        // pixels is the framebuffer's.
        assets::anim_step(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        cycle::step(&self.model, &mut self.world);
        raster::fill(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        view::drain(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        // The tick publishes, and its sound with it (04 §7a), an inline
        // tone's call made first (effects.rs).
        effects::step(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        sound::publish(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        self.world.ticks += 1;
        Ok(())
    }

    /// What the record carries beyond the program's compared state: the
    /// traced map cells, `display`, and statements named by line with the
    /// write log (wlog.rs).
    pub fn set_shape(&mut self, shape: TraceShape) {
        self.world.shape = shape;
    }

    /// What the compiler's placement decides that the run reads: each
    /// seamless change's stream set, each part's tiles and the scenes that
    /// hold each sprite (change.rs; open question 475). What it leaves
    /// out streams no tile.
    pub fn set_placement(&mut self, placement: Placement) {
        self.world.placement = placement;
    }

    /// The state now, as the trace records it.
    pub fn record(&self) -> TraceRecord {
        trace::record(&self.model, &self.world)
    }

    /// The state now, copied cheaply for a record built later by
    /// [`Interp::record_of`].
    pub(crate) fn snapshot(&self) -> snapshot::Snapshot<'a> {
        snapshot::Snapshot::of(&self.model, &self.world)
    }

    /// [`Interp::snapshot`] into `snap`, reusing its buffers.
    pub(crate) fn snapshot_into(&self, snap: &mut snapshot::Snapshot<'a>) {
        snap.take(&self.model, &self.world);
    }

    /// The record of a state this run's [`Interp::snapshot`] copied.
    pub(crate) fn record_of(&self, snap: &snapshot::Snapshot<'a>) -> TraceRecord {
        snap.record(&self.model, &self.world.shape)
    }

    /// Sets a traced field's raw value between ticks.
    pub fn poke(&mut self, p: &Poke) -> Result<(), RunError> {
        trace::poke(&self.model, &mut self.world, p)
    }

    /// The APU register writes the last tick published, as `(address,
    /// value)` pairs in order: the record's `sound`, without building a
    /// record. Empty before the first tick and on a tick that wrote none.
    pub fn sound_writes(&self) -> &[(u16, u8)] {
        &self.world.sound
    }

    /// Whether the program reaches std.sound. The ROM writes the mix (master
    /// volume and pan) at start-up only then, which a song driver reads back.
    pub fn has_sound(&self) -> bool {
        self.model.sound.is_some()
    }

    /// The `music` statements the last tick ran, in order.
    pub fn music_events(&self) -> &[MusicEvent] {
        &self.world.music_events
    }

    /// The voices the song may not touch at the last tick's end.
    pub fn voice_mask(&self) -> u8 {
        music::voice_mask(&self.model, &self.world)
    }

    /// The ticks run so far: the next tick's number.
    pub fn ticks(&self) -> u32 {
        self.world.ticks
    }

    /// What the current scene's raster bands give each screen line, as
    /// the last tick's phase 6 filled them (raster.rs).
    pub fn bands(&self) -> &Bands {
        &self.world.bands
    }

    /// The tile kind of the map tile the video memory cell at `address`
    /// holds, as the drains so far have landed it; None for a cell never
    /// written or holding something else (a glyph, a picture's tile). The
    /// oracle compares it with the ROM's bytes (ldh-oracle streamer.rs).
    pub fn tile_kind_at(&self, address: u16) -> Option<u16> {
        match self.world.screen.cell(Some(address)) {
            Some(screen::Cell::Tile { kind, .. }) => Some(kind),
            _ => None,
        }
    }

    /// The kind of the map cell the hardware cell at `address` shows and
    /// which of its tiles it is: 0 for a `cell 8` cell, and 0 to 3 for one
    /// of a `cell 16` cell's two-by-two block, the top row first. None
    /// where no map tile has landed.
    pub fn tile_kind_and_tile_at(&self, address: u16) -> Option<(u16, u8)> {
        match self.world.screen.cell(Some(address)) {
            Some(screen::Cell::Tile {
                kind,
                cell16,
                col,
                row,
                ..
            }) => Some((kind, if cell16 { row * 2 + col } else { 0 })),
            _ => None,
        }
    }

    /// The frame the screen shows now, drawn from `art` (frame.rs): what
    /// the last tick's drain landed, at its scroll and bands, with its
    /// objects. A host renders it (07 ▸ Portability).
    pub fn frame(&self, art: &Art) -> Framebuffer {
        frame::render(&self.model, &self.world, art)
    }

    /// The BGP the screen shows now (04 §7 ▸ The background's palette):
    /// the byte `art` gives the palette `bg.pal` last set, `$E4` when none
    /// is set since the scene started, lightened by an `await fade`'s
    /// shift; None when `art` gives no byte for the palette set.
    pub fn bgp(&self, art: &Art) -> Option<u8> {
        frame::bg_byte(&self.model, &self.world, art)
            .map(|b| frame::lightened(b, self.world.screen.shift))
    }

    /// The object table the screen shows now, drawn from `art` (oam.rs):
    /// each entry's screen position, in table order, what a ROM's shadow
    /// OAM holds less OAM's origin (ldh-oracle compares the two).
    pub fn object_positions(&self, art: &Art) -> Vec<(i32, i32)> {
        oam::table(&self.model, &self.world, art)
            .iter()
            .map(|o| (o.x, o.y))
            .collect()
    }

    /// [`Interp::object_positions`]'s table with each entry's tile data and
    /// flips, all a ROM's shadow OAM and tile memory show of an object.
    pub fn objects<'s>(&'s self, art: &'s Art) -> Vec<Object<'s>> {
        oam::table(&self.model, &self.world, art)
    }

    /// The run's warnings so far, 08's W- diagnostics, each site's once,
    /// in the order they first warned (warn.rs): what `ldh run` prints
    /// beside its result and `ldh trace` leaves out.
    pub fn warnings(&self) -> &[ldh_diag::Diagnostic] {
        self.world.warnings.list()
    }

    /// The scene running now.
    pub fn scene(&self) -> &'a str {
        self.model.scenes[self.world.scene_index].name
    }
}

/// The program's scenes by name, in the typed AST's order.
fn scene_names(model: &Model<'_>) -> Vec<String> {
    model.scenes.iter().map(|s| s.name.to_owned()).collect()
}

/// Runs `program` for `input.ticks` ticks with its keys and pokes, and gives
/// the record after each tick.
pub fn trace(checked: &Checked<'_>, input: &Input) -> Result<Vec<TraceRecord>, RunError> {
    trace_shaped(checked, input, TraceShape::default())
}

/// [`trace`], each record carrying what `shape` asks for.
pub fn trace_shaped(
    checked: &Checked<'_>,
    input: &Input,
    shape: TraceShape,
) -> Result<Vec<TraceRecord>, RunError> {
    let mut interp = Interp::new(checked)?;
    interp.set_shape(shape);
    let mut out = Vec::with_capacity(input.ticks as usize);
    drive(&mut interp, input, &mut |i| {
        out.push(i.record());
        Control::Go
    })?;
    Ok(out)
}

/// A world before power-on for `model`: in scene `start`, with the random
/// streams `rng`, no `var` set and no scene field started.
pub(crate) fn blank_world<'a>(
    model: &Model<'a>,
    start: usize,
    rng: Vec<RandStream>,
    step_budget: u32,
) -> World<'a> {
    World {
        vars: Vec::new(),
        scene_index: start,
        scene: lifecycle::start_state(&model.scenes[start], Vec::new()),
        groups: lifecycle::empty_groups(model),
        spawn_order: Vec::new(),
        played: Vec::new(),
        observed: None,
        ticks: 0,
        held: Buttons::default(),
        prev: Buttons::default(),
        rng,
        suspension: None,
        goto: None,
        emit_depth: 0,
        depth: 0,
        steps: 0,
        step_budget,
        consts: Default::default(),
        maps: Vec::new(),
        scene_map: None,
        cur: None,
        wlog: Vec::new(),
        queue: Default::default(),
        screen: Default::default(),
        flush_through: None,
        in_cut_body: false,
        cut: None,
        fade_in: None,
        shade_in: None,
        seamless_draw: None,
        camera: view::origin(),
        bg_pal: None,
        warnings: Default::default(),
        shape: TraceShape::default(),
        sound_step: Default::default(),
        sound: Vec::new(),
        music: crate::music::Current::default(),
        music_events: Vec::new(),
        effect: None,
        change: None,
        stream_left: 0,
        placement: Default::default(),
        looks: parts::power_on(model.typed),
        part_waiting: Default::default(),
        parts_loaded: parts::Loaded::power_on(model.typed),
        starved: Default::default(),
        epoch: 0,
        sram: Default::default(),
        bands: Default::default(),
        band_line: None,
        replaced: Vec::new(),
        it: Vec::new(),
        edit_logs: Default::default(),
        stream: None,
        cycling: crate::cycle::Cycling::default(),
        canvases: crate::canvas::power_on(model),
        canvas_held: false,
        anim: Default::default(),
    }
}
