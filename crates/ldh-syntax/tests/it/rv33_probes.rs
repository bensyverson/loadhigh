//! Review rv33's probes of commits afee2a0 (the `c ?.up : .down`
//! look-ahead, conditional.rs ▸ c_conditional_ahead) and 93a7f13 (the
//! `& ^ |` mix refusal, bitmix.rs). A probe marked
//! `#[ignore = "rv33 F<n>: …"]` asserts the correct behavior and fails
//! today; the rest pin what was checked and found sound.

use ldh_diag::Diagnostic;

fn errors(src: &str) -> Vec<Diagnostic> {
    ldh_syntax::check("t.ldh", src).errors().to_vec()
}

fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n  y = 2\n}}\n")
}

/// Each error as `CODE line:col message`.
fn report(src: &str) -> Vec<String> {
    errors(src)
        .iter()
        .map(|d| {
            format!(
                "{} {}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

// ---- the C-conditional look-ahead on real chains -------------------------------

/// `expect within E : C` has its own `:` (ldh.lark's test_stmt), so a
/// spaced chain in `E` is a chain: scripts/ldh_grammar_check.py accepts
/// this program, and ldh-syntax gives D-COND-SPELLING (a drift, and a
/// false refusal of a correct test).
#[test]
#[ignore = "rv33 F1: c_conditional_ahead reads expect within's `:` as a C conditional's"]
fn a_spaced_chain_before_expect_withins_colon_is_a_chain() {
    let src = "test t \"x\" {\n  expect within b ?.n : c == 1\n}\n";
    assert_eq!(report(src), Vec::<String>::new());
}

/// An array rule's upper bound is followed by its own `:` (ldh.lark's
/// array_rule): the Python checker accepts, ldh-syntax refuses with
/// "unexpected `?.`; expected `:`".
#[test]
#[ignore = "rv33 F1: c_conditional_ahead reads an array rule's `:` as a C conditional's"]
fn a_spaced_chain_as_an_array_rules_bound_is_a_chain() {
    assert_eq!(
        report(&body("x = [for i in 0..b ?.n : i]")),
        Vec::<String>::new()
    );
}

/// Sound: a hole's format `:` does not trip the look-ahead, nor does a
/// tuple's comma, nor a named argument's leading `:`.
#[test]
fn spaced_chains_beside_other_colons_stay_chains() {
    for s in [
        "text \"{b ?.hp:3}\" at (0, 0)",
        "x = (b ?.n, c)",
        "x = f(k: b ?.n)",
    ] {
        assert_eq!(report(&body(s)), Vec::<String>::new(), "{s}");
    }
}

// ---- `& ^ |` mixes -------------------------------------------------------------

/// Sound: a mix is judged within one level, so parentheses, brackets,
/// arguments, `&&` and a comparison split it.
#[test]
fn a_mix_split_by_another_level_is_accepted() {
    for s in [
        "x = (a & b) | (c ^ d)",
        "x = a[b & c] | d",
        "x = f(a & b, c | d)",
        "x = a & b && c | d",
        "x = a & b == c | d",
        "x = [for i in a & b..c | d : i]",
    ] {
        assert_eq!(report(&body(s)), Vec::<String>::new(), "{s}");
    }
}

/// Sound: the Rust message keeps a leading `~` and a cast in both
/// readings (the Python one drops the `~`: see the report, SUSPECTED).
#[test]
fn a_mixs_readings_keep_a_unary_operand_whole() {
    let r = report(&body("x = ~a & b | c"));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("(~a & b) | c"), "{r:?}");
}
