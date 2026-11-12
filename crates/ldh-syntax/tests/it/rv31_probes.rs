//! Review rv31 probes, syntax side: optional chaining `?.` and `??`
//! (commit 620435f). A defect probe asserts the correct behavior and is
//! ignored with its finding's number; the rest pin what was checked and
//! found sound. scripts/ldh.lark gives the same accept or reject on every
//! program here (checked by this review with the Python checker).

use ldh_diag::Diagnostic;

fn errors(src: &str) -> Vec<Diagnostic> {
    ldh_syntax::check("t.ldh", src).errors().to_vec()
}

fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

fn first(src: &str) -> String {
    errors(src).first().map_or("accepts".to_owned(), |e| {
        format!("{}:{}: {}", e.primary.line, e.primary.col, e.code.name())
    })
}

/// F8: `c ?.up : .down`, a C conditional with no space after `?`, now lexes
/// `?.` and is a plain D-SYNTAX at the `:`, where `c ? .up : .down` and
/// `c ?.5 : 1` keep D-COND-SPELLING and its fix.
#[test]
#[ignore = "rv31 F8: `c ?.up : .down` lost the D-COND-SPELLING recovery to the ?. token"]
fn rv31_f8_a_c_conditional_before_an_implicit_member_is_recovered() {
    assert_eq!(
        first(&body("x = flag ?.up : .down")),
        "2:12: D-COND-SPELLING"
    );
}

#[test]
fn rv31_older_forms_beside_the_new_tokens_keep_their_reading() {
    assert_eq!(
        first(&body("x = flag ? .up : .down")),
        "2:12: D-COND-SPELLING"
    );
    assert_eq!(first(&body("x = c ?.5 : 1")), "2:9: D-COND-SPELLING");
    assert_eq!(first(&body("x = c ? a ?? b : d")), "2:9: D-COND-SPELLING");
    assert_eq!(first(&body("var c: Ball?=none")), "accepts");
    assert_eq!(first("proc f(b: Ball?, c: Foe?) { }\n"), "accepts");
    assert_eq!(first(&body("x = a??b")), "accepts");
    assert_eq!(first(&body("x = a ?? .5")), "accepts");
    assert_eq!(first(&body("x = b?._a")), "accepts");
}

/// Precedence corners both grammars accept.
#[test]
fn rv31_coalesce_beside_unary_comparison_and_logic() {
    for src in [
        "x = !a ?? b",
        "x = -a ?? b",
        "x = a == b ?? c",
        "x = a ?? b == c ?? d",
        "x = a..b ?? c",
        "x = a ?? b && c",
        "x = a ?? b is .Up",
        "x = a ?? if c { 1 } else { 2 }",
        "x = (a ?? b) ?? c",
        "set_x(a ?? b, c ?? d)",
        "x = [a ?? b, c]",
        "x = (b)?.hp",
        "x = b?.hp(1)?.c[2]",
        "b?.hp[0]?.c = 1",
    ] {
        assert_eq!(first(&body(src)), "accepts", "{src}");
    }
}

/// A unary operand keeps its operator in both readings (the Python
/// checker's message drops it: scripts/ldh_grammar_coalesce.py, F10).
#[test]
fn rv31_the_two_readings_keep_a_unary_operator() {
    let errs = errors(&body("x = a ?? -b + 1"));
    assert!(
        errs[0].message.contains("a ?? (-b + 1) or (a ?? -b) + 1"),
        "{}",
        errs[0].message
    );
}

/// A line may not break before `??` or `?.` (both grammars).
#[test]
fn rv31_a_line_break_before_the_new_tokens_ends_the_statement() {
    assert_eq!(first(&body("x = b?.hp\n    ?? 0")), "3:5: D-SYNTAX");
    assert_eq!(first(&body("x = b\n    ?.hp")), "3:5: D-SYNTAX");
}

/// Long chains: past the tree limit the parser reports, never overflows;
/// a long place of `?.` links is flat and parses.
#[test]
fn rv31_long_chains_parse_or_report_without_overflow() {
    let _ = errors(&body(&format!("x = a{}", "?.b".repeat(10000))));
    let _ = errors(&body(&format!("x = {}a", "a ?? ".repeat(10000))));
    assert!(errors(&body(&format!("a{}?.b = 1", "?.b".repeat(20000)))).is_empty());
}
