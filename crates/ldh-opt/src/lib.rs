//! R7's optimization passes over LIR (design part 06 ▸ Optimization
//! passes over LIR): each rewrites a lowered [`Program`] into one the
//! backend emits with fewer cycles and the same behavior, between
//! ldh-lower and ldh-gb. They are target-neutral: they read the LIR and
//! nothing of the SM83 (the temporaries' count is LIR's own,
//! [`ldh_ir::lir::TEMP_BYTES`]).
//!
//! Each pass is switchable ([`Passes`]), so each one's gain is measured
//! against the program without it (`ldh build --passes …`, `ldh ir
//! --passes …`). They run in 06's order whatever order they are named in.
//!
//! What every pass keeps: every op with an effect beyond its destination
//! (a call, an `emit`, a queue write, a spawn, a random draw, a store to
//! state) stays, in its order, so the traced fields' values at each tick's
//! end and the write queue's records, which the drain's B and E costs
//! price, are what the unoptimized program makes. Only the values in
//! temporaries and in routines' private frames ([`ops::Private`]) move;
//! a place may be named another way that reaches the same bytes (a field
//! at a fixed base as its address, a read through a pointer that always
//! holds one address as that place), and a read of a value every write
//! agrees on may become that constant.
//!
//! That is executable: [`optimize_checked`] runs the passes as [`optimize`]
//! does and, after each, compares every script's and routine's effects
//! with what they were, naming the first pass, unit and event that
//! differ (effects.rs says what it compares and what it does not see).
//! The oracle's and the examples' tests run it; `ldh build` does not.
//!
//! A core crate: it does no I/O (design part 07 ▸ Portability).

#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod absolute;
mod across;
mod across_def;
mod effect_form;
mod effect_graph;
mod effect_walk;
mod effects;
mod fold;
mod forward;
mod inline;
mod kept;
mod known;
mod live;
pub mod ops;
mod results;
mod specialize;

use ldh_ir::lir::Program;

pub use effects::{Checked, Violation, check_pass, check_step, optimize_checked};
pub use inline::INLINE_OPS;

/// One pass, in 06's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    /// A research candidate (rulings ▸ Ninety-second round 9): a field of
    /// a script's owner at a fixed address (a scene, a kind with one slot)
    /// read and written there, not through the base.
    Absolute,
    /// 06's pass 1: a small routine's body expanded at each call.
    Inline,
    /// 06's pass 2: a value every caller passes the same (a map handle, a
    /// top-level `let` record) read as the constant it is.
    Specialize,
    /// 06's pass 5: an op on known values replaced by its result, by the
    /// run-time rules (an op that would stop the interpreter stays).
    Fold,
    /// What makes inlining pay (06 ▸ pass 1: "removing the call's argument
    /// copies and return"): a value copied into a frame slot, or an
    /// address stored for `rarg`, carried to its reads; stores no read
    /// needs removed; a value computed into a slot only to be copied on
    /// computed into the copy's destination; a routine's result written
    /// where its one caller copies it, and a local it returns built where
    /// it returns it (results.rs); a copy between private places, and a
    /// button's bool, read where it came from across blocks (across.rs);
    /// and each call's and emit's saved temporaries cut to those live
    /// across it.
    Forward,
}

impl Pass {
    /// Every pass, in the order they run.
    pub const ALL: [Pass; 5] = [
        Pass::Absolute,
        Pass::Inline,
        Pass::Specialize,
        Pass::Fold,
        Pass::Forward,
    ];

    /// Its name on the command line.
    pub const fn name(self) -> &'static str {
        match self {
            Pass::Absolute => "absolute",
            Pass::Inline => "inline",
            Pass::Specialize => "specialize",
            Pass::Fold => "fold",
            Pass::Forward => "forward",
        }
    }

    pub fn from_name(s: &str) -> Option<Pass> {
        Pass::ALL.into_iter().find(|p| p.name() == s)
    }
}

/// The passes to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passes(Vec<Pass>);

impl Passes {
    pub fn all() -> Passes {
        Passes(Pass::ALL.to_vec())
    }

    pub fn none() -> Passes {
        Passes(Vec::new())
    }

    pub fn only(list: &[Pass]) -> Passes {
        let mut v = list.to_vec();
        v.sort();
        v.dedup();
        Passes(v)
    }

    pub fn has(&self, p: Pass) -> bool {
        self.0.contains(&p)
    }

    /// `all`, `none`, or pass names joined by commas (`inline,forward`).
    pub fn parse(s: &str) -> Result<Passes, String> {
        match s {
            "all" => return Ok(Passes::all()),
            "none" => return Ok(Passes::none()),
            _ => {}
        }
        let mut list = Vec::new();
        for name in s.split(',') {
            list.push(Pass::from_name(name.trim()).ok_or_else(|| {
                format!(
                    "`{name}` is not a pass: all, none, or some of {}",
                    Pass::ALL.map(Pass::name).join(", ")
                )
            })?);
        }
        Ok(Passes::only(&list))
    }
}

impl Default for Passes {
    fn default() -> Passes {
        Passes::all()
    }
}

/// `p` rewritten by each pass of `passes`, in 06's order. With inlining,
/// forwarding also runs first: it cuts the temporaries each call keeps to
/// the live ones, so more callees fit LIR's [`TEMP_BYTES`] beside them.
/// Specialization runs again after forwarding, which removes stores that
/// kept a byte from being known.
///
/// [`TEMP_BYTES`]: ldh_ir::lir::TEMP_BYTES
pub fn optimize(p: &mut Program, passes: &Passes) {
    let run: Result<(), std::convert::Infallible> = drive(p, passes, &mut |_, p, pass| Ok(pass(p)));
    let Ok(()) = run;
}

/// Where in [`optimize`]'s order a pass runs: a pass runs more than once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub pass: Pass,
    pub stage: Stage,
}

/// Which of a pass's runs a [`Step`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The pass runs once.
    Once,
    /// Forwarding before inlining, to cut the temporaries calls keep.
    BeforeInline,
    /// Round `n` (from 1) of the passes after inlining.
    Round(usize),
    /// Forwarding's results written in place (results.rs), after round
    /// `n`'s forwarding: a step of its own, so the frame bytes it renames
    /// are private before it as after (an `Addr` that forwarding drops
    /// exposes them before forwarding, effects.rs).
    Results(usize),
    /// Forwarding across blocks (across.rs), once, after the rounds.
    Across,
    /// Forwarding again, when [`Stage::Across`] changed anything: the
    /// stores no read needs now, and the temporaries calls keep.
    AfterAcross,
    /// The routines no call is left to dropped, after every pass.
    DropUncalled,
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.pass.name())?;
        match self.stage {
            Stage::Once => Ok(()),
            Stage::BeforeInline => write!(f, " (before inlining)"),
            Stage::Round(n) => write!(f, " (round {n})"),
            Stage::Results(n) => write!(f, " (results in place, round {n})"),
            Stage::Across => write!(f, " (across blocks)"),
            Stage::AfterAcross => write!(f, " (after across blocks)"),
            Stage::DropUncalled => write!(f, " (dropping uncalled routines)"),
        }
    }
}

/// One pass's run on a program, whether it changed anything.
type Run<'a> = &'a mut dyn FnMut(&mut Program) -> bool;

/// [`optimize`]'s order, each run of a pass handed to `around`, which
/// calls it (and may look at the program before and after).
fn drive<E>(
    p: &mut Program,
    passes: &Passes,
    around: &mut dyn FnMut(Step, &mut Program, Run<'_>) -> Result<bool, E>,
) -> Result<(), E> {
    let has = |pass| passes.has(pass);
    let step = |pass, stage| Step { pass, stage };
    if has(Pass::Absolute) {
        around(step(Pass::Absolute, Stage::Once), p, &mut |p| {
            absolute::run(p)
        })?;
    }
    if has(Pass::Inline) && has(Pass::Forward) {
        around(step(Pass::Forward, Stage::BeforeInline), p, &mut |p| {
            forward::run(p);
            false
        })?;
    }
    if has(Pass::Inline) {
        around(step(Pass::Inline, Stage::Once), p, &mut |p| {
            inline::run(p);
            false
        })?;
    }
    for round in 1..=ROUNDS {
        let mut changed = false;
        if has(Pass::Specialize) {
            changed |= around(step(Pass::Specialize, Stage::Round(round)), p, &mut |p| {
                specialize::run(p)
            })?;
        }
        if has(Pass::Fold) {
            let specialized = has(Pass::Specialize);
            changed |= around(step(Pass::Fold, Stage::Round(round)), p, &mut |p| {
                fold::run(p, specialized)
            })?;
        }
        if has(Pass::Forward) {
            around(step(Pass::Forward, Stage::Round(round)), p, &mut |p| {
                forward::run(p);
                false
            })?;
            around(step(Pass::Forward, Stage::Results(round)), p, &mut |p| {
                results::run(p);
                false
            })?;
        }
        if !changed {
            break;
        }
    }
    if has(Pass::Forward) {
        let across = around(step(Pass::Forward, Stage::Across), p, &mut |p| {
            across::run(p)
        })?;
        if across {
            around(step(Pass::Forward, Stage::AfterAcross), p, &mut |p| {
                forward::run(p);
                false
            })?;
        }
    }
    if has(Pass::Inline) {
        around(step(Pass::Inline, Stage::DropUncalled), p, &mut |p| {
            inline::drop_uncalled(p);
            false
        })?;
    }
    Ok(())
}

/// The most rounds of the passes after inlining.
const ROUNDS: usize = 3;
