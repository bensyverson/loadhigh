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
    /// The game's `target:` names a machine this `ldh` does not build.
    UnknownTarget,
}

impl ErrorCode {
    /// Every code, in `ldh help exit-codes` order.
    pub const ALL: &'static [ErrorCode] = &[
        ErrorCode::BadRequest,
        ErrorCode::NotBuilt,
        ErrorCode::SourceUnreadable,
        ErrorCode::UnknownTarget,
    ];

    /// The snake_case name printed after `ldh: `.
    pub const fn name(self) -> &'static str {
        match self {
            ErrorCode::BadRequest => "bad_request",
            ErrorCode::NotBuilt => "not_built",
            ErrorCode::SourceUnreadable => "source_unreadable",
            ErrorCode::UnknownTarget => "unknown_target",
        }
    }

    /// The exit an error of this code ends `ldh` with.
    pub const fn exit(self) -> ExitCode {
        match self {
            ErrorCode::BadRequest | ErrorCode::NotBuilt => ExitCode::Usage,
            ErrorCode::SourceUnreadable | ErrorCode::UnknownTarget => ExitCode::Unreadable,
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
            ErrorCode::UnknownTarget => Some("the game's target: is not one this ldh builds"),
        }
    }
}
