//! Why a program does not lower.

use std::fmt;

/// A lowering failure. `Unsupported` is a construct this edition's
/// lowering has no row for yet (a table defect to report, never lowered by
/// improvisation); `Internal` is a broken invariant, such as a `waits`
/// fact the checker gave that the code disagrees with: a compiler crash,
/// never a silent divergence (06 ▸ Trails).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowerError {
    /// The checker did not accept the program.
    NotRunnable,
    Unsupported {
        what: String,
        at: String,
    },
    /// A construct the checker accepts and neither executor runs yet: the
    /// interpreter stops it too, so `ldh run` is no remedy. (A canvas was
    /// one until the interpreter ran it; nothing is one now.)
    Unbuilt {
        what: String,
        at: String,
    },
    Internal(String),
    /// A real limit of the machine, reached by the program as written: not
    /// a construct the backend lacks, so no later edition lowers it. `what`
    /// names the arithmetic; `remedy` is the author's way out.
    Limit {
        what: String,
        remedy: String,
    },
    /// A placement that runs past WRAM, with the figures that say why.
    /// The backend's limit, not a construct it lacks: the program is too
    /// big for the machine as written.
    Overrun(Box<WramOverrun>),
}

/// One half of WRAM (the emitter keeps a section on one side of $D000,
/// as rgblink's WRAM0 and WRAMX): where it starts, what it can hold, and
/// what the placements before the refused one use of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WramHalf {
    pub name: &'static str,
    pub from: u32,
    /// Its bytes, the stack's taken out of the last.
    pub size: u32,
    pub used: u32,
}

/// A placement that does not fit in WRAM ([`LowerError::Overrun`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WramOverrun {
    /// What overran, as the refusal names it: "a program whose state and
    /// write queue overrun WRAM".
    pub what: String,
    /// The `.ldh` place the region is for, or empty.
    pub at: String,
    /// The region that did not fit: "write queue", "shadow OAM".
    pub region: String,
    /// The bytes the region needs, in one piece on one side of $D000.
    pub need: u32,
    /// Where it would start once placed on its half, and where the
    /// placements before it end; the bytes between are padding.
    pub start: u32,
    pub end: u32,
    /// The bytes left for it from `start` to the stack.
    pub available: u32,
    /// WRAM's bytes less the stack's, and the stack's.
    pub capacity: u32,
    pub stack: u32,
    pub halves: Vec<WramHalf>,
    /// The largest symbols placed before it, biggest first.
    pub largest: Vec<(String, u32)>,
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LowerError::NotRunnable => f.write_str("the program does not check"),
            // A whole-program refusal (the union past WRAM) has no line.
            LowerError::Unsupported { what, at } if at.is_empty() => {
                write!(f, "the backend does not lower {what} yet")
            }
            LowerError::Unsupported { what, at } | LowerError::Unbuilt { what, at } => {
                write!(f, "{at}: the backend does not lower {what} yet")
            }
            LowerError::Limit { what, .. } => f.write_str(what),
            LowerError::Internal(why) => write!(f, "internal lowering error: {why}"),
            LowerError::Overrun(o) => f.write_str(&o.message()),
        }
    }
}

impl std::error::Error for LowerError {}
