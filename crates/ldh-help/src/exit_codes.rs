//! The house exit codes (07 ▸ Verbs ▸ Exit codes): the type `ldh` exits
//! with, and the table `ldh help exit-codes` prints from it.

use serde::Serialize;

use crate::error_code::ErrorCode;
use crate::page::{ErrorCodeRow, ExitCodeRow};

/// How an `ldh` run ended, as the house table numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExitCode {
    Success,
    /// The check ran and the answer is no: an error was found.
    No,
    /// The invocation itself was malformed.
    Usage,
    Conflict,
    /// The target could not be read or built.
    Unreadable,
    Environment,
}

impl ExitCode {
    /// Every code, in the table's order.
    pub const ALL: &'static [ExitCode] = &[
        ExitCode::Success,
        ExitCode::No,
        ExitCode::Usage,
        ExitCode::Conflict,
        ExitCode::Unreadable,
        ExitCode::Environment,
    ];

    /// The process exit status.
    pub const fn code(self) -> u8 {
        match self {
            ExitCode::Success => 0,
            ExitCode::No => 1,
            ExitCode::Usage => 2,
            ExitCode::Conflict => 3,
            ExitCode::Unreadable => 4,
            ExitCode::Environment => 5,
        }
    }

    /// The table's wording.
    pub const fn meaning(self) -> &'static str {
        match self {
            ExitCode::Success => "success",
            ExitCode::No => "clean negative",
            ExitCode::Usage => "usage",
            ExitCode::Conflict => "conflict or budget",
            ExitCode::Unreadable => "target unreadable or unbuildable",
            ExitCode::Environment => "environment",
        }
    }
}

/// The rows of `ldh help exit-codes`, each with its CLI error codes.
pub(crate) fn rows() -> Vec<ExitCodeRow> {
    ExitCode::ALL
        .iter()
        .map(|&c| ExitCodeRow {
            code: c.code(),
            meaning: c.meaning(),
            errors: ErrorCode::ALL
                .iter()
                .filter(|e| e.exit() == c)
                .map(|e| ErrorCodeRow {
                    code: e.name(),
                    gloss: e.gloss(),
                })
                .collect(),
        })
        .collect()
}
