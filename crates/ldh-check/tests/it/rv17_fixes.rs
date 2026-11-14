//! The fixes of review rv17 (leaf `va2Fvz`): each value position of an
//! event is typed on its own, by the earliest `emit` in source order whose
//! value there has a known type, whatever its other values do (04 ▸
//! Events); arrays of different number types disagree; a proc or task in a
//! hole of a top-level `let` or `var`, bare or qualified, draws the code it
//! draws in a body.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

// ---- each value position on its own ----------------------------------------

// ---- arrays ------------------------------------------------------------------

// ---- holes of top-level lets and vars ----------------------------------------

#[test]
fn a_proc_in_a_hole_of_a_top_level_var_has_the_top_level_remedy() {
    let src = "use std.sequencer\nvar T: text = \"a {sequencer.load(1)} {rand(0, 3)}\"\n";
    // `sequencer.load` has no result, so its hole is D-NO-RESULT (rulings ▸
    // Forty-sixth round 9), and that alone: a call with no result is not
    // D-PROC-IN-EXPRESSION as well (rulings ▸ Forty-seventh round 1; this
    // expected both before). `rand` keeps the top-level remedy.
    let mut got = all(src);
    assert!(
        got[0].starts_with("D-NO-RESULT: sequencer.load(1) has no result"),
        "{got:#?}"
    );
    got.remove(0);
    assert_eq!(got.len(), 1, "{got:#?}");
    for d in &got {
        assert!(d.starts_with("D-PROC-IN-EXPRESSION"), "{got:#?}");
        assert!(
            d.contains("call it in a proc, keep its result in a var, and name the var in the hole"),
            "{got:#?}"
        );
    }
}

#[test]
fn a_qualified_member_that_is_no_proc_in_a_hole_is_clean() {
    let src = "use std.sound\nlet T: text = \"{sound.P2} {sound.fresh}\"\n";
    assert_eq!(all(src), Vec::<String>::new());
}
