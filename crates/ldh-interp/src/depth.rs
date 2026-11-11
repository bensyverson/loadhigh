//! The nesting guard: how deep the interpreter's recursion may go before
//! the run stops with `Limit::Depth`, sized so that the programs measured
//! below stop before they overflow a 2 MiB thread (review rv22 M11, rv25
//! F1 and F8). It is a measured bound, not a proof: a frame that grows
//! past its weight, or a recursion path that charges nothing, breaks it.
//!
//! Nesting is counted in units of `UNIT_BYTES` of a debug build's stack.
//! Every host recursion charges its weight for each level, at one place on
//! the cycle: `eval` (with `binary`'s right operand, the nesting forms, and
//! user and built-in calls), a callable's body run (from an expression or a
//! statement), a race branch's run, a `finally` run, an `emit`'s handler
//! entries, a spawn's defaults and arguments, and an abort of races nested
//! in branches. Blocks and loops are frames in a trail's `Vec`, not host
//! recursion, and a left-nested chain of operators is folded in a loop
//! (eval.rs ▸ left_chain). Two recursions charge nothing: race.rs ▸
//! freeze_waits (a few dozen bytes a level, run from phase 3's top level)
//! and a constant's first read through a `fn` (consts.rs; its `eval` and
//! call are charged).
//!
//! Measured 2026-11-11 (Apple M1, cargo 1.99.1, debug build) with a
//! temporary probe: the address of a local at `eval`, `run`, `stmt`,
//! `emit` and `deeper`, against one taken in `trace`, recording the
//! largest excess of the stack used over the units charged, over programs
//! that nest each path (tests/it/rv25/stack.rs, rv25_probes.rs,
//! rv22/limits.rs), run with `RUST_MIN_STACK=268435456 cargo test -p
//! ldh-interp --test it -- <filter> --nocapture --test-threads 1`. The
//! excess stayed at the tick's own frames, at most 16,496 bytes, for every
//! path and depth, so the walk never takes more than `BUDGET_BYTES` plus
//! that. Re-measure after adding to any frame on these paths: the tests in
//! stack.rs and the `the_deepest_*` tests abort if a frame grows past its
//! weight.

use crate::error::{Fault, Limit, R};
use crate::exec::Exec;

/// The stack one unit stands for.
pub const UNIT_BYTES: usize = 850;

/// How many units may nest: 1,768,000 bytes. 255 nested calls, one short
/// of `ldh check`'s limit for those, take 2,045.
pub const MAX_DEPTH: u32 = 2_080;

/// Every `eval` level: 1,668 bytes at most when it goes through `binary`,
/// `paren` or `unary` (a unary minus).
pub const EVAL_WEIGHT: u32 = 2;

/// A `fn` or `proc` call, past its `eval` (or, called as a statement, past
/// `stmt`): nested calls take about 6,240 bytes a level in all.
pub const CALL_WEIGHT: u32 = 6;

/// A built-in call, past its `eval`: 4,372 bytes a level in all.
pub const BUILTIN_WEIGHT: u32 = 4;

/// A cast, index, `if` or tuple, past its `eval`: 3,780 bytes a level in
/// all (a cast).
pub const FORM_WEIGHT: u32 = 3;

/// A binary operator's right operand: 2,651 bytes a level in all.
pub const RHS_WEIGHT: u32 = 2;

/// A callable's body run (`run`, `step`, `block_step`, `stmt` and the
/// statement's helper on the stack), past the call's own weight: a chain of
/// calls, each from its callee's body, takes 9,984 bytes a level in all
/// from an expression (13 units), and 7,968 as statements (11 units).
pub const BODY_WEIGHT: u32 = 5;

/// A `race` or `par` branch's run (`race_turn` and `run`): races nested in
/// branches take 8,400 bytes a level, so the guard stops them at about 189
/// levels, where `ldh check` accepts 256.
pub const RACE_WEIGHT: u32 = 11;

/// An `emit`'s handler entries (`emit` through `enter`, `resume` and the
/// handler's `run` to the next `emit`): 10,592 bytes a level. 63 nested
/// `emit`s, one short of the run-time bound, take 882 units.
pub const EMIT_WEIGHT: u32 = 14;

/// A `finally` run (`run_finally` and `run`, through the race it ends):
/// races nested in `finally` bodies, each ended by a branch, take 8,640
/// bytes a level.
pub const FINALLY_WEIGHT: u32 = 11;

/// A spawn (`spawn` and `start_fields`), past the call in a default that
/// spawns again: 14,832 bytes a level in all with its `eval`, call and
/// body (19 units).
pub const SPAWN_WEIGHT: u32 = 6;

/// An abort of the races nested in a branch (`abort` and
/// `abort_branches`). Not measured on its own: such an abort runs no
/// deeper than the races it ends ran when they started, each charged
/// `RACE_WEIGHT`; this is a margin.
pub const ABORT_WEIGHT: u32 = 3;

/// The bytes the guard lets the walk take.
pub const BUDGET_BYTES: usize = MAX_DEPTH as usize * UNIT_BYTES;

// At most 85% of a spawned thread's default 2 MiB.
const _: () = assert!(BUDGET_BYTES <= 2 * 1024 * 1024 * 85 / 100);

impl Exec<'_, '_> {
    /// Enters `units` more nesting at `at`, or stops past `MAX_DEPTH`.
    pub(crate) fn deeper(&mut self, units: u32, at: &str) -> R<()> {
        if self.world.depth + units > MAX_DEPTH {
            return Err(Fault::limit(Limit::Depth, at));
        }
        self.world.depth += units;
        Ok(())
    }

    /// Leaves `units` of nesting entered with `deeper`.
    pub(crate) fn shallower(&mut self, units: u32) {
        self.world.depth -= units;
    }
}
