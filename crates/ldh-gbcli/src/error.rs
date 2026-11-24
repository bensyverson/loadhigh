//! What can stop the harness, each with the house exit it ends `ldh` with
//! (cli-design ▸ Exit codes) and a remedy (▸ Errors that teach).

use std::fmt;

use gbcli_protocol::{ErrorBody, PROTOCOL_VERSION};

/// What a gbcli of the wrong protocol answered to `version`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FoundProtocol {
    /// Its protocol number.
    Version(u32),
    /// An error, kept as gbcli gave it: a gbcli from before the `version`
    /// op answers it `bad_request`.
    NoVersion(Box<ErrorBody>),
}

/// A harness failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HarnessError {
    /// The gbcli binary could not be started (07 ▸ How `ldh` talks to
    /// gbcli: "the target's harness is missing").
    Missing { binary: String, why: String },
    /// gbcli speaks another protocol than the one this `ldh` was built
    /// against.
    ProtocolMismatch { found: FoundProtocol, want: u32 },
    /// gbcli answered a request with an error, passed through verbatim
    /// (07: never rewritten), with the request it answered.
    Gbcli {
        request: String,
        error: Box<ErrorBody>,
    },
    /// A tick's boundary run met gbcli's frame budget before the tick
    /// counter moved: the tick took more than `frames` frames, or hung.
    /// `error` is gbcli's own refusal, kept for its exit code.
    TickTooLong {
        tick: u32,
        frames: u64,
        error: Box<ErrorBody>,
    },
    /// gbcli's pipe broke, or it answered something that is not a response.
    Pipe(String),
    /// The layout or the `.sym` cannot drive a run: a symbol the `.sym`
    /// lacks, a tick counter of the wrong type, a key the harness does not
    /// read yet.
    Layout(String),
}

impl HarnessError {
    /// The house exit code.
    pub fn exit_code(&self) -> u8 {
        match self {
            HarnessError::Gbcli { error, .. } | HarnessError::TickTooLong { error, .. } => {
                error.exit
            }
            HarnessError::Layout(_) => 4,
            HarnessError::Missing { .. }
            | HarnessError::ProtocolMismatch { .. }
            | HarnessError::Pipe(_) => 5,
        }
    }

    /// The next thing to do.
    pub fn remedy(&self) -> String {
        match self {
            HarnessError::Missing { .. } => {
                "build gbcli (`cargo build` in its checkout) and pass its path".into()
            }
            HarnessError::ProtocolMismatch { want, .. } => {
                format!("install the gbcli whose protocol is {want}")
            }
            HarnessError::Gbcli { error, .. } => error.remedy.clone(),
            HarnessError::TickTooLong { .. } => {
                "a tick that long is a hang or a runaway loop, or work to split over ticks: \
                 ldh run shows the same ticks on the interpreter, ldh measure what each costs"
                    .into()
            }
            HarnessError::Pipe(_) => {
                "run it again; if it recurs, run the request by hand with `gbcli serve`".into()
            }
            HarnessError::Layout(_) => "fix the layout map, or rebuild the ROM and its .sym".into(),
        }
    }
}

impl fmt::Display for HarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HarnessError::Missing { binary, why } => {
                write!(
                    f,
                    "the target's harness is missing: gbcli (`{binary}`): {why}"
                )
            }
            HarnessError::ProtocolMismatch {
                found: FoundProtocol::Version(found),
                want,
            } => write!(
                f,
                "gbcli speaks protocol {found}, and this ldh was built against protocol {want}"
            ),
            HarnessError::ProtocolMismatch {
                found: FoundProtocol::NoVersion(error),
                want,
            } => write!(
                f,
                "gbcli answered `version` with {}: {}, so it does not speak protocol {want}, which this ldh was built against",
                code_name(error),
                error.message
            ),
            HarnessError::Gbcli { request, error } => {
                write!(
                    f,
                    "gbcli: request {request}: {}: {}",
                    code_name(error),
                    error.message
                )
            }
            HarnessError::TickTooLong { tick, frames, .. } => {
                write!(f, "tick {tick} took more than {frames} frames on the ROM")
            }
            HarnessError::Pipe(why) => write!(f, "gbcli serve: {why}"),
            HarnessError::Layout(why) => write!(f, "layout: {why}"),
        }
    }
}

impl std::error::Error for HarnessError {}

/// The code's wire spelling, as gbcli prints it.
fn code_name(error: &ErrorBody) -> String {
    serde_json::to_value(error.code)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{:?}", error.code))
}

/// Refuses a gbcli whose protocol is not the one this crate was built
/// against: the protocol crate's own [`PROTOCOL_VERSION`].
pub fn check_protocol(found: u32) -> Result<(), HarnessError> {
    if found == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(HarnessError::ProtocolMismatch {
            found: FoundProtocol::Version(found),
            want: PROTOCOL_VERSION,
        })
    }
}
