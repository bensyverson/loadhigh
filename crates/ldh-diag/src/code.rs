//! What every code carries: its severity and whether `ldh fix` can apply it.

use serde::{Serialize, Serializer};

pub use crate::catalog::Code;

/// How serious a diagnostic is. A code's prefix fixes its default (08 ▸
/// Style guide 8); `--deny-warnings` and `--deny CODE` promote a diagnostic
/// by changing [`crate::Diagnostic::severity`], never its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// `D-`: the program won't compile.
    Error,
    /// `W-`: it compiles, but is probably wrong. Never changes an exit code
    /// unless `--deny-warnings` promotes it (07 ▸ Verbs).
    Warning,
    /// `L-`: it compiles; a matter of style or risk.
    Lint,
}

impl Severity {
    /// The word the text rendering prints: `error`, `warning` or `lint`.
    pub const fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Lint => "lint",
        }
    }
}

/// Whether `ldh fix` can apply a code's fix (08's `fixable` mark).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fixability {
    /// 08 marks it `fixable`.
    Always,
    /// 08 marks it `fixable when …`: the emitting check decides per site
    /// whether it can attach an edit.
    Sometimes,
    /// No fix: the remedy needs the author's judgment.
    Never,
}

impl Code {
    /// The code's default severity, read from its prefix (08 ▸ Style guide 8).
    pub const fn severity(self) -> Severity {
        match self.name().as_bytes()[0] {
            b'D' => Severity::Error,
            b'W' => Severity::Warning,
            _ => Severity::Lint,
        }
    }

    /// The variant whose catalog name is `name` (`"D-WAIT-ZERO"`), if any.
    pub fn from_name(name: &str) -> Option<Code> {
        Code::ALL.iter().copied().find(|c| c.name() == name)
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}
