//! A second machine a test runs on in lockstep with the interpreter (07 ▸
//! `ldh test`, `--on rom` and `--on both`): the host's harness, behind a
//! trait so this crate stays pure. Each tick the harness hands it the
//! buttons held and the interpreter's record as the tick starts (after
//! the test's own statements, whose writes it pokes) and as it ends,
//! which it compares with its own. While the two agree on every compared
//! field at every tick, an `expect` that reads only compared state (what
//! rom_reads.rs admits) has the same value on both, so the interpreter's
//! verdict is the ROM's; the first tick they differ ends the companion's
//! run as a divergence, naming the tick and the field. What a condition
//! reads that the record does not carry (`shown`, `played`, a map cell)
//! reaches the companion as an [`Observation`] with the interpreter's
//! answer, matched the same way; the statements only the ROM judges (its
//! measurements, `screen`) reach it as observations it judges itself.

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
    /// A statement only the ROM judges (its measurements, `screen`) was
    /// false there: the statement and what it found.
    Failed { at: Located, message: String },
}

/// What a test read that the record does not carry, handed to the
/// companion as the test reads it (observe.rs): each with the
/// interpreter's value for the companion to match, or for a ROM-only
/// statement what the ROM must judge. `ticks` in [`Companion::observe`]
/// is the ticks run when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// `shown(text)`: each screen row's map cells, as the interpreter's
    /// screen reads them, and its answer. The ROM's answer is its cells'
    /// tiles there once the tick's frame has drained, and not faded blank.
    Shown {
        text: String,
        rows: Vec<Vec<Option<u16>>>,
        value: bool,
    },
    /// `played(sfx)` and the interpreter's answer: a `play` of it ran in
    /// the tick just run.
    Played { sfx: String, value: bool },
    /// A map cell `tile_at` or `props_at` read, and the tile kind the
    /// interpreter found there.
    Tile {
        map: String,
        col: u16,
        row: u16,
        kind: u16,
    },
    /// `scroll_x_at(line)`, `scroll_y_at(line)` or `show_at(line)` read on
    /// a line of the screen (07 ▸ `ldh test`, Revision 1557), and the
    /// interpreter's answer: the scroll byte, or 1 for a shown line and 0
    /// for a blank one. The ROM's answer is gbcli's entry for that line in
    /// the frame the tick just run published. A line past the screen's last
    /// is a bounds check on the interpreter and never reaches the ROM.
    Line { read: LineRead, line: u8, value: u8 },
    /// `screen "file" masking …`: the screen's cells the comparison
    /// covers and what the interpreter's screen holds in each.
    Screen {
        at: Located,
        cells: Vec<(u16, Option<crate::screen::Cell>)>,
        /// Each owned tile a cell shows (a variable font's), its pixels as
        /// landed, 1bpp, row 0 first: the ROM's tile data must agree.
        owned: Vec<(u16, [u8; 8])>,
    },
    /// `expect lag OP v` or `expect tear OP v` (either way round): the
    /// measurement, the comparison as written and the other side's value.
    Measure {
        at: Located,
        text: String,
        which: Measure,
        cmp: Cmp,
        other: i64,
        measure_left: bool,
    },
}

/// What a line read asks of a drawn line ([`Observation::Line`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineRead {
    /// `scroll_x_at`: SCX as the line began drawing.
    ScrollX,
    /// `scroll_y_at`: SCY as the line began drawing.
    ScrollY,
    /// `show_at`: LCDC's background bit as the line began drawing.
    Show,
}

impl LineRead {
    /// The built-in's name as a test writes it.
    pub fn word(self) -> &'static str {
        match self {
            LineRead::ScrollX => "scroll_x_at",
            LineRead::ScrollY => "scroll_y_at",
            LineRead::Show => "show_at",
        }
    }
}

/// The ROM's measurements a test reads (07 ▸ `ldh test`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// The frames the ROM lost since the test's first tick.
    Lag,
    /// The drain stops that tore a group not opted in, since power-on.
    Tear,
}

/// A comparison's operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    /// Whether `a OP b` holds.
    pub fn holds(self, a: i64, b: i64) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Ne => a != b,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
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

    /// What the test read after `ticks` ticks that the record does not
    /// carry. An `Err` ends the test's run here; a companion that reads
    /// none skips the test.
    fn observe(&mut self, ticks: u32, o: Observation) -> Result<(), RomOutcome> {
        let _ = (ticks, o);
        Err(RomOutcome::Skipped {
            at: None,
            why: "it reads what this machine does not observe".into(),
        })
    }

    /// The screen's visible cells as the test left them, each with what
    /// the interpreter's screen holds there, handed over once as the
    /// test's body ends: the ROM's tile at each, once the last tick's
    /// frame has drained, must hold the pixels the interpreter draws for
    /// the cell (cell_art.rs ▸ `cell_tile`). No statement of the test
    /// asks for it: every test is held to it, so a ROM that draws other
    /// tiles than the interpreter cannot pass. A machine with no art to
    /// hold to leaves the default.
    fn look(
        &mut self,
        ticks: u32,
        cells: Vec<(u16, Option<crate::screen::Cell>)>,
    ) -> Result<(), RomOutcome> {
        let _ = (ticks, cells);
        Ok(())
    }

    /// The test's `power_cycle`: the machine turned off and on keeping its
    /// battery's RAM, the buttons held still held (07 ▸ `ldh test`);
    /// `power_on` is the interpreter's record after its own cycle, before
    /// the next tick. An `Err` ends the test's run here; a companion that
    /// cannot skips the test.
    fn power_cycle(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        let _ = power_on;
        Err(RomOutcome::Skipped {
            at: None,
            why: "it power-cycles, which this machine does not run".into(),
        })
    }

    /// The test's `sav "file"`: the save RAM's bytes from here on are
    /// `bytes`, the file's, which the interpreter loaded and checked are
    /// the game's save RAM's size (07 ▸ `ldh test`). An `Err` ends the
    /// test's run here; a companion that cannot skips the test.
    fn load_battery(&mut self, bytes: &[u8]) -> Result<(), RomOutcome> {
        let _ = bytes;
        Err(RomOutcome::Skipped {
            at: None,
            why: "it loads a battery save (`sav`), which this machine does not run".into(),
        })
    }

    /// The test's body ended: an observation still waiting on the ROM
    /// (one read once a tick's frame has drained) is judged, then the run
    /// stops.
    fn finish(&mut self) -> Result<(), RomOutcome> {
        self.end();
        Ok(())
    }

    /// The test ended; whatever runs it may stop.
    fn end(&mut self) {}
}
