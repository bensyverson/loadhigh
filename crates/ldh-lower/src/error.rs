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
            LowerError::Internal(why) => write!(f, "internal lowering error: {why}"),
        }
    }
}

impl std::error::Error for LowerError {}
