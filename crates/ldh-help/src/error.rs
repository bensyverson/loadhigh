//! Why `ldh help` gave no page: every case is a usage error (exit 2).

use serde::Serialize;

use crate::exit_codes::ExitCode;
use crate::page::Row;

/// The house exit code of a usage error (07 ▸ Verbs ▸ Exit codes).
pub const USAGE_EXIT: u8 = ExitCode::Usage.code();

/// A help request that names nothing `ldh help` has. Each carries what the
/// reader needs to retype it: the nearest names and the full list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HelpError {
    /// `ldh help <word>` where the word is no topic, layer or verb.
    UnknownTopic {
        word: String,
        near: Vec<&'static str>,
        topics: Vec<&'static str>,
    },
    /// `ldh help recipes <word>` where the word matches no recipe; never an
    /// empty success (07 ▸ Documentation layers ▸ Recipes).
    UnknownRecipeWord {
        word: String,
        near: Vec<String>,
        goals: Vec<Row>,
    },
    /// `ldh help <CODE>` where the code is not in the catalog.
    UnknownCode {
        word: String,
        near: Vec<&'static str>,
        codes: Vec<&'static str>,
    },
    /// `ldh help std <module>` where the word is no embedded module.
    UnknownStdModule {
        word: String,
        near: Vec<&'static str>,
        modules: Vec<&'static str>,
    },
    /// A layer 07 designs that this `ldh` does not have yet. A usage error,
    /// as a deferred feature is (07 ▸ Verbs), never an empty page.
    NotBuilt { layer: Layer },
    /// More words than the request takes.
    ExtraWords {
        extra: Vec<String>,
        usage: &'static str,
    },
}

/// A help layer that is designed but not built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "layer", rename_all = "kebab-case")]
pub enum Layer {
    /// `ldh help schema <name>`: the machine-readable schemas.
    Schema,
    /// `ldh help <verb>`, the same page as `ldh <verb> --help`.
    Verb { verb: &'static str },
}

impl HelpError {
    /// The process exit code this error ends `ldh` with.
    pub const fn exit_code(&self) -> u8 {
        USAGE_EXIT
    }
}
