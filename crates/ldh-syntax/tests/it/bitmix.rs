//! Rulings ▸ Fifty-second round 6 (question 390 (a)), syntax side, as
//! scripts/test_ldh_grammar_bitmix.py pins them for the Python checker:
//! `&`, `^` and `|` share one level and associate left; an unparenthesized
//! mix of two different ones (`a & b | c`) is D-SYNTAX at the first
//! operator that differs from those before it, the message showing both
//! readings. A chain of one operator, and a mix whose operands are
//! parenthesized, are fine.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

/// `stmt` as the one statement of a proc: it starts at 2:3.
fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

/// The only error, asserted to be D-SYNTAX at `at`.
#[track_caller]
fn refused_at(src: &str, at: (u32, u32)) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    let d = errs[0].clone();
    assert_eq!(d.code, Code::Syntax, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
    d
}

#[test]
fn a_chain_of_one_operator_is_fine() {
    for op in ["&", "^", "|"] {
        assert_parses(&body(&format!("x = a {op} b {op} c")));
    }
}

#[test]
fn parenthesized_mixes_are_fine() {
    assert_parses(&body("x = (a & b) | c"));
    assert_parses(&body("x = a & (b | c)"));
    assert_parses(&body("x = (a ^ b) & (c | d)"));
}

#[test]
fn a_mix_is_refused_showing_both_readings() {
    let d = refused_at(&body("x = a & b | c"), (2, 13));
    assert!(d.message.contains("unexpected `|`"), "{}", d.message);
    assert!(d.message.contains("(a & b) | c"), "{}", d.message);
    assert!(d.message.contains("a & (b | c)"), "{}", d.message);
}

#[test]
fn every_pair_of_different_operators_is_refused() {
    for first in ["&", "^", "|"] {
        for second in ["&", "^", "|"] {
            if first != second {
                refused_at(&body(&format!("x = a {first} b {second} c")), (2, 13));
            }
        }
    }
}

#[test]
fn the_first_operator_that_differs_is_named() {
    let d = refused_at(&body("x = a & b & c | d ^ e"), (2, 17));
    assert!(d.message.contains("(a & b & c) | d"), "{}", d.message);
    assert!(d.message.contains("a & b & (c | d)"), "{}", d.message);
}

#[test]
fn operands_of_tighter_operators_are_whole() {
    let d = refused_at(&body("x = a << 1 & b + 2 | c"), (2, 22));
    assert!(d.message.contains("(a << 1 & b + 2) | c"), "{}", d.message);
    assert!(d.message.contains("a << 1 & (b + 2 | c)"), "{}", d.message);
}

#[test]
fn a_mix_inside_parentheses_is_refused() {
    refused_at(&body("x = (a | b & c) + 1"), (2, 14));
}

#[test]
fn a_mix_in_a_condition_and_a_template_hole_is_refused() {
    refused_at(&body("if a & b ^ c > 0 {\n  }"), (2, 12));
    let errs = errors(&body("text \"{a | b & c}\" at (0, 0)"));
    assert_eq!(errs.len(), 1, "{errs:#?}");
    assert!(
        errs[0].message.contains("a | (b & c)"),
        "{}",
        errs[0].message
    );
}

/// The message is the Python checker's, word for word (fixtures/ compare
/// them).
#[test]
fn the_message_matches_the_python_checkers() {
    let d = refused_at(&body("x = a & b | c"), (2, 13));
    assert_eq!(
        d.message,
        "unexpected `|`; expected parentheses, since & and | read two ways: (a & b) | c or a & (b | c)"
    );
}
