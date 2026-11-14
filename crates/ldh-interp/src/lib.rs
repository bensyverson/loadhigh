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

mod arith;
mod builtins;
mod call;
mod consts;
mod control;
mod depth;
mod dir_vec;
mod draw;
mod error;
mod eval;
mod exec;
mod forms;
mod harness;
mod harness_show;
mod lifecycle;
mod matching;
mod memory;
mod model;
mod place;
mod race;
mod report;
mod scheduler;
mod session;
mod stmts;
mod task;
mod test_run;
mod trace;
mod trail;
mod value;

pub use error::{DebugCheck, Limit, OPTIONAL_CHAIN, OverflowOp, REFUSED, RunError, Unsupported};
pub use exec::STEPS_PER_TICK;
pub use session::{
    Control, DEFAULT_LOGIC_TICKS, Keys, RunEnd, RunOptions, Verdict, drive, key_changes,
    run_verdict,
};
pub use test_run::{
    Located, TestCounts, TestFailure, TestOptions, TestOutcome, TestReport, TestRun, TestStatus,
    TestsError, run_tests,
};
pub use value::MISTYPED;

use ldh_check::Checked;
use ldh_ir::{Button, Input, Poke, TraceRecord};

use ldh_tables::RandStream;

use crate::exec::Exec;
use crate::memory::{Buttons, OwnerId, World};
use crate::model::{Model, plain_init};
use crate::value::store_as;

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
        let typed = checked
            .runnable()
            .ok_or_else(|| Unsupported::new(REFUSED, ""))?;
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
        let mut world = World {
            vars: Vec::new(),
            scene_index: start,
            scene: lifecycle::start_state(&model.scenes[start], Vec::new()),
            groups: lifecycle::empty_groups(&model),
            spawn_order: Vec::new(),
            ticks: 0,
            held: Buttons::default(),
            prev: Buttons::default(),
            rng,
            suspension: None,
            goto: None,
            emit_depth: 0,
            depth: 0,
            steps: 0,
            step_budget: options.step_budget,
            consts: Default::default(),
        };
        for v in &model.vars {
            let value = match (plain_init(v), v.init) {
                (Some(value), _) => value,
                (None, model::Init::Expr(e)) => {
                    let mut exec = Exec {
                        model: &model,
                        world: &mut world,
                        owner: OwnerId::Scene,
                        label: None,
                        running: crate::exec::Running::Trail,
                    };
                    let at = exec.text(&e.origin);
                    exec.value(e, &mut Default::default(), 0)
                        .and_then(|x| store_as(x, &v.storage, at))
                        .map_err(|f| f.at_tick(0))?
                }
                (None, _) => unreachable!("plain_init covers every other start"),
            };
            world.vars.push(value);
        }
        lifecycle::start_scene(&model, &mut world, start).map_err(|f| f.at_tick(0))?;
        Ok(Interp { model, world })
    }

    /// Runs one tick with `held` the buttons held: phases 1 to 6 (04 ▸ 3).
    pub fn tick(&mut self, held: &[Button]) -> Result<(), RunError> {
        let tick = self.world.ticks;
        self.world.steps = 0;
        // Phase 1: the latch, opposing directions masked.
        self.world.prev = self.world.held;
        self.world.held = Buttons::latch(held);
        scheduler::logic(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        lifecycle::phase5(&self.model, &mut self.world).map_err(|f| f.at_tick(tick))?;
        // Phase 6 draws, which is part 2's; it ends the tick.
        self.world.ticks += 1;
        Ok(())
    }

    /// The state now, as the trace records it.
    pub fn record(&self) -> TraceRecord {
        trace::record(&self.model, &self.world)
    }

    /// Sets a traced field's raw value between ticks.
    pub fn poke(&mut self, p: &Poke) -> Result<(), RunError> {
        trace::poke(&self.model, &mut self.world, p)
    }

    /// The ticks run so far: the next tick's number.
    pub fn ticks(&self) -> u32 {
        self.world.ticks
    }

    /// The scene running now.
    pub fn scene(&self) -> &str {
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
    let mut interp = Interp::new(checked)?;
    let mut out = Vec::with_capacity(input.ticks as usize);
    drive(&mut interp, input, &mut |i| {
        out.push(i.record());
        Control::Go
    })?;
    Ok(out)
}
