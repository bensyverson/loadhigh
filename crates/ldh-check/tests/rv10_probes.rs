//! Probes from the independent review (rv10) of 0f12cf1, the sound service:
//! `voices`, D-VOICE-UNKNOWN and D-VOICES-UNDECLARED. Each is ignored and
//! fails while the behavior it names is missing; run them with
//! `cargo test -p ldh-check --test rv10_probes -- --ignored`.

fn check_any(src: &str) -> Vec<(String, u32)> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line))
        .collect()
}

/// `(code, line)` of every diagnostic; `src` must parse.
fn diags(src: &str) -> Vec<(String, u32)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    check_any(src)
}

/// 08 ▸ D-VOICES-UNDECLARED: "At the program's first call, in source
/// order, of a `std.sound` proc that acts on a voice". A call through a
/// selective import, `use std.sound { pulse }`, is such a call, and
/// 04 §7a's interpreter stop fires on it alike; the checker is silent,
/// because `note_voice_call` runs only from `std_callee`, which sees only
/// the `sound.f` spelling (crates/ldh-check/src/std_members.rs:64).
#[test]
#[ignore = "rv10: a call through `use std.sound { pulse }` is not counted"]
fn a_selectively_imported_voice_call_is_voices_undeclared() {
    let src = "use std.sound { pulse, Tone }\nscene Title {\n  pulse(.one, Tone(), 0)\n  loop { yield }\n}\n";
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l)| c == "D-VOICES-UNDECLARED" && *l == 3),
        "want D-VOICES-UNDECLARED at :3, got {got:?}"
    );
}
