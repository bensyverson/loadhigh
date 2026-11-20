//! A second machine a test runs on in lockstep with the interpreter (07 ▸
//! `ldh test`, `--on rom` and `--on both`): the host's harness, behind a
//! trait so this crate stays pure. Each tick the harness hands it the
//! buttons held and the interpreter's record as the tick starts (after
//! the test's own statements, whose writes it pokes) and as it ends,
//! which it compares with its own. While the two agree on every compared
//! field at every tick, an `expect` that reads only compared state (what
//! rom_reads.rs admits) has the same value on both, so the interpreter's
//! verdict is the ROM's; the first tick they differ ends the companion's
//! run as a divergence, naming the tick and the field.

use ldh_ir::{Button, Layout, TraceRecord};

use crate::test_run::Located;

/// How a test ended on the companion, where it did not simply agree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RomOutcome {
    /// It agreed with the interpreter at every tick: the test's verdict on
    /// the ROM is the interpreter's.
    Agreed,
    /// Not run there: the statement, and why (rom_reads.rs, or a write the
    /// layout does not place).
    Skipped { at: Option<Located>, why: String },
    /// The first field that differs: the record's tick as the trace
    /// numbers it (06 ▸ Trace format), the path and each side's value.
    Diverged {
        tick: u32,
        path: String,
        interpreter: String,
        rom: String,
    },
    /// The companion could not run it (the harness failed).
    Error(String),
}

/// The other machine: the host builds it once and the test runner starts
/// it afresh for each test.
pub trait Companion {
    /// The layout map of what it can read: what an `expect` may read, and
    /// the record's shape on the interpreter's side.
    fn layout(&self) -> &Layout;

    /// Powers on afresh for a test; `power_on` is the interpreter's record
    /// before tick 0, the state the test's first statements change.
    fn begin(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome>;

    /// One tick with `held`: `before` is the interpreter's record as the
    /// tick starts, `after` once it ran. An `Err` ends the test's run here.
    fn tick(
        &mut self,
        held: &[Button],
        before: &TraceRecord,
        after: &TraceRecord,
    ) -> Result<(), RomOutcome>;

    /// The test ended; whatever runs it may stop.
    fn end(&mut self) {}
}
