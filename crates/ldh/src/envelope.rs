//! The `--json` envelope every verb answers in, gbcli's protocol shape
//! (rulings ▸ Twenty-eighth round 2): `{ok, rev?, result | error, warnings}`
//! on one line, so an agent that reads one tool's `.ok` and `.error.code`
//! reads both. `rev` is left out where a verb's revisions are narrower than
//! the whole answer, as `check`'s are per file, inside its result. One
//! error carries a result beside it: `ldh test`'s exit 3, whose rows are
//! the state the budget left ([`error_with`]). `warnings` is the CLI's own warnings (a key event `ldh run` never
//! applied); a checker's warning diagnostics are part of its result.

use serde::Serialize;

use crate::error::CliError;

#[derive(Serialize)]
struct Envelope<'a, T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<&'a T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a CliError>,
    warnings: &'a [String],
}

/// A verb's result, enveloped, ending in a newline.
pub fn ok(result: &impl Serialize) -> String {
    ok_warning(result, &[])
}

/// A verb's result and the CLI's warnings, enveloped.
pub fn ok_warning(result: &impl Serialize, warnings: &[String]) -> String {
    line(&Envelope {
        ok: true,
        result: Some(result),
        error: None,
        warnings,
    })
}

/// An error, enveloped, ending in a newline.
pub fn error(e: &CliError) -> String {
    line(&Envelope::<()> {
        ok: false,
        result: None,
        error: Some(e),
        warnings: &[],
    })
}

/// An error with the state it left attached as the result (an exit 3
/// whose rows still print: cli-design ▸ Exit codes, "last state
/// attached"), enveloped.
pub fn error_with(e: &CliError, result: &impl Serialize, warnings: &[String]) -> String {
    line(&Envelope {
        ok: false,
        result: Some(result),
        error: Some(e),
        warnings,
    })
}

fn line(value: &impl Serialize) -> String {
    // Every result holds only strings, integers, bools and string-keyed
    // structs, which always serialize.
    let mut out = serde_json::to_string(value).expect("the envelope serializes");
    out.push('\n');
    out
}
