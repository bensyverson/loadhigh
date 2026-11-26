//! The codes of `ldh`'s own errors, the CLI's rather than a program's: each
//! prints as `ldh: CODE: message`, then `remedy: …`, and `ldh help
//! exit-codes` lists it under its exit (rulings ▸ Twenty-eighth round 2).
//! A code gbcli has keeps gbcli's name where the meaning is the same, so an
//! agent that branches on one tool's codes branches on both. Diagnostics
//! keep their own `D-`/`W-`/`L-` codes, a separate namespace.

use serde::Serialize;

use crate::exit_codes::ExitCode;

/// One kind of CLI error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The invocation is malformed: an unknown verb, flag, help name or
    /// target, a missing value, an argument too many or not UTF-8, a PATH
    /// that is not a `.ldh` file. gbcli's code of the same name.
    BadRequest,
    /// A verb or help page 07 designs that this `ldh` has not built yet.
    NotBuilt,
    /// The sources a PATH names could not be loaded.
    SourceUnreadable,
    /// A debug check stopped `ldh trace` (07 ▸ Verbs: exit 1 unless
    /// `--allow-debug`); `ldh run` reports it in its result instead.
    DebugCheck,
    /// A tick ran past the interpreter's step budget: reproducible, unlike
    /// the wall guard. gbcli's code for its emulated budget.
    BudgetExhausted,
    /// The host-time guard ended the run: not reproducible. gbcli's code.
    WallGuard,
    /// The game has errors, so it cannot run; gbcli's `build_failed` is the
    /// same exit for sources RGBDS refuses.
    CheckFailed,
    /// A file changed since the `--rev` an act verb was given for it
    /// (`ldh fix`), so nothing was written. gbcli's code for a session
    /// that moved past its `--rev`.
    RevMismatch,
    /// The interpreter does not run a construct the game uses yet. gbcli's
    /// code for what its core cannot do.
    Unsupported,
    /// A file `ldh` writes (`run --trace FILE`) could not be written.
    /// gbcli's code.
    IoFailed,
    /// gbcli refused to convert the game's art (`run --shot`): an image or
    /// font it could not read or that breaks a hardware limit; or the
    /// lowering's own limit (a canvas past the background's tiles). gbcli's
    /// code, its message kept.
    BuildFailed,
    /// gbcli, the `dmg` target's converter and harness, is missing, speaks
    /// another protocol, or failed (its own fault, such as `internal` or a
    /// session code, kept in the message; question 612 (a)). gbcli's code
    /// for a missing tool.
    ToolchainMissing,
}

impl ErrorCode {
    /// Every code, in `ldh help exit-codes` order.
    pub const ALL: &'static [ErrorCode] = &[
        ErrorCode::BadRequest,
        ErrorCode::NotBuilt,
        ErrorCode::SourceUnreadable,
        ErrorCode::DebugCheck,
        ErrorCode::BudgetExhausted,
        ErrorCode::WallGuard,
        ErrorCode::CheckFailed,
        ErrorCode::RevMismatch,
        ErrorCode::Unsupported,
        ErrorCode::IoFailed,
        ErrorCode::BuildFailed,
        ErrorCode::ToolchainMissing,
    ];

    /// The snake_case name printed after `ldh: `.
    pub const fn name(self) -> &'static str {
        match self {
            ErrorCode::BadRequest => "bad_request",
            ErrorCode::NotBuilt => "not_built",
            ErrorCode::SourceUnreadable => "source_unreadable",
            ErrorCode::DebugCheck => "debug_check",
            ErrorCode::BudgetExhausted => "budget_exhausted",
            ErrorCode::WallGuard => "wall_guard",
            ErrorCode::CheckFailed => "check_failed",
            ErrorCode::RevMismatch => "rev_mismatch",
            ErrorCode::Unsupported => "unsupported",
            ErrorCode::IoFailed => "io_failed",
            ErrorCode::BuildFailed => "build_failed",
            ErrorCode::ToolchainMissing => "toolchain_missing",
        }
    }

    /// The exit an error of this code ends `ldh` with.
    pub const fn exit(self) -> ExitCode {
        match self {
            ErrorCode::DebugCheck => ExitCode::No,
            ErrorCode::BadRequest | ErrorCode::NotBuilt => ExitCode::Usage,
            ErrorCode::BudgetExhausted | ErrorCode::WallGuard | ErrorCode::RevMismatch => {
                ExitCode::Conflict
            }
            ErrorCode::SourceUnreadable | ErrorCode::CheckFailed | ErrorCode::BuildFailed => {
                ExitCode::Unreadable
            }
            ErrorCode::Unsupported | ErrorCode::IoFailed | ErrorCode::ToolchainMissing => {
                ExitCode::Environment
            }
        }
    }

    /// What `ldh help exit-codes` says beside the name, when the name alone
    /// does not say it (gbcli glosses the same way).
    pub const fn gloss(self) -> Option<&'static str> {
        match self {
            ErrorCode::BadRequest => None,
            ErrorCode::NotBuilt => Some("a verb or help page this ldh has not built yet"),
            ErrorCode::SourceUnreadable => Some(
                "a PATH, folder or file that is missing, unreadable or not UTF-8, a folder \
                 with no .ldh file, or a folder link that loops",
            ),
            ErrorCode::DebugCheck => Some("a debug check stopped ldh trace"),
            ErrorCode::BudgetExhausted => Some("a tick ran past --step-budget; reproducible"),
            ErrorCode::WallGuard => Some("host time ran past --wall-guard; not reproducible"),
            ErrorCode::CheckFailed => Some("the game has errors, so it cannot run"),
            ErrorCode::RevMismatch => Some("a file changed since its --rev; nothing was written"),
            ErrorCode::Unsupported => Some(
                "the game uses a construct the interpreter does not run, or the backend does not lower, yet",
            ),
            ErrorCode::IoFailed => Some("a file ldh writes could not be written"),
            ErrorCode::BuildFailed => Some(
                "gbcli refused to build the ROM or convert the game's art, or the game passes a hardware limit",
            ),
            ErrorCode::ToolchainMissing => {
                Some("gbcli is missing, speaks another protocol, or failed; LDH_GBCLI names it")
            }
        }
    }
}
