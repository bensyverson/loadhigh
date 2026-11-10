//! The `--json` envelope every verb answers in, gbcli's protocol shape
//! (rulings ▸ Twenty-eighth round 2): `{ok, rev?, result | error, warnings}`
//! on one line, so an agent that reads one tool's `.ok` and `.error.code`
//! reads both. `rev` is left out where a verb's revisions are narrower than
//! the whole answer, as `check`'s are per file, inside its result.
//! `warnings` is the CLI's own warnings, none today; a checker's warning
//! diagnostics are part of its result.

use serde::Serialize;

use crate::error::CliError;

#[derive(Serialize)]
struct Envelope<'a, T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<&'a T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a CliError>,
    warnings: [&'a str; 0],
}

/// A verb's result, enveloped, ending in a newline.
pub fn ok(result: &impl Serialize) -> String {
    line(&Envelope {
        ok: true,
        result: Some(result),
        error: None,
        warnings: [],
    })
}

/// An error, enveloped, ending in a newline.
pub fn error(e: &CliError) -> String {
    line(&Envelope::<()> {
        ok: false,
        result: None,
        error: Some(e),
        warnings: [],
    })
}

fn line(value: &impl Serialize) -> String {
    // Every result holds only strings, integers, bools and string-keyed
    // structs, which always serialize.
    let mut out = serde_json::to_string(value).expect("the envelope serializes");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ldh_help::ErrorCode;

    #[test]
    fn a_result_and_an_error_take_gbclis_keys_in_order() {
        #[derive(Serialize)]
        struct R {
            n: u8,
        }
        assert_eq!(
            ok(&R { n: 1 }),
            "{\"ok\":true,\"result\":{\"n\":1},\"warnings\":[]}\n"
        );
        let e = CliError::new(ErrorCode::BadRequest, "m", "r");
        assert_eq!(
            error(&e),
            "{\"ok\":false,\"error\":{\"code\":\"bad_request\",\"exit\":2,\"message\":\"m\",\"remedy\":\"r\"},\"warnings\":[]}\n"
        );
    }
}
