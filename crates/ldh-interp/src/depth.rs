//! The nesting guard: how deep expressions and calls may nest before the run
//! stops with `Limit::Depth`, so that no program the checker accepts can
//! overflow the host's stack (review rv22 M11).
//!
//! Nesting is counted in units of `UNIT_BYTES` of a debug build's stack, the
//! deepest any one `eval` level was measured to take; each path that stacks
//! more per level adds its own weight, measured the same way. The guard then
//! holds the walk to `BUDGET_BYTES`, 1.69 MiB, inside the 2 MiB a spawned
//! thread gets by default, leaving the rest for the tick's own frames.
//! Measured 2026-11-11 (Apple M1, cargo 1.99.1, debug build) with a
//! temporary probe, the address of a local in `eval` against one in
//! `trace`, its lowest reach divided by the nesting, over the
//! `rv22::limits::the_deepest_*` programs run with
//! `RUST_MIN_STACK=268435456 cargo test -p ldh-interp --test it -- the_deepest
//! --nocapture --test-threads 1`. The deepest of them stopped by the guard
//! (a 4,095-level call chain) reached 1,717,088 bytes below `trace`.
//! Re-measure after adding to any frame on these paths: those tests
//! overflow if a frame grows past its weight.

use crate::error::{Fault, Limit, R};
use crate::exec::Exec;

/// The stack one unit stands for.
pub const UNIT_BYTES: usize = 850;

/// How many units may nest: 1,768,000 bytes. A 1,019-term sum, the longest
/// `ldh check` accepts, takes 2,040, and 256 nested calls, its limit for
/// those, 2,050.
pub const MAX_DEPTH: u32 = 2_080;

/// Every `eval` level: 1,668 bytes at most when it goes through `binary`,
/// `paren` or `unary` (a unary minus; a left-nested sum 1,583).
pub const EVAL_WEIGHT: u32 = 2;

/// A `fn` or `proc` call in an expression, past its `eval`: 6,308 bytes a
/// level in all.
pub const CALL_WEIGHT: u32 = 6;

/// A built-in call, past its `eval`: 4,372 bytes a level in all.
pub const BUILTIN_WEIGHT: u32 = 4;

/// A cast, index, `if` or tuple, past its `eval`: 3,780 bytes a level in
/// all (a cast).
pub const FORM_WEIGHT: u32 = 3;

/// A binary operator's right operand: 2,651 bytes a level in all.
pub const RHS_WEIGHT: u32 = 2;

/// A callable's body run (`run` and `stmt` on the stack), past the call's
/// own weight: a chain of calls, each from its callee's body, takes 27,646
/// bytes a level in all.
pub const BODY_WEIGHT: u32 = 25;

/// A `race` or `par` branch's run (`race_turn` and `run`): races nested in
/// branches take 10,773 bytes a level, so the guard stops them at about 160
/// levels, where `ldh check` accepts 256.
pub const RACE_WEIGHT: u32 = 13;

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
