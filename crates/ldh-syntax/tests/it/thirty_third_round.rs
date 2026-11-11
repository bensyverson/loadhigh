//! Rulings ▸ Thirty-third round 1 (open question 69), syntax side, as
//! scripts/test_ldh_grammar_thirty_third.py pins it for the Python checker:
//! an array may be written as a rule, `[for NAME in A..B: EXPR]`, wherever
//! an array literal may stand. The name is one identifier, the range is
//! `A..B` (never `..=`), and a line break may come before the `]`. Where a
//! rule may stand and what its expression may read is ldh-check's rule.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Expr;
use ldh_syntax::{check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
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

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

// ---- accepted -----------------------------------------------------------------

#[test]
fn a_top_level_let_may_be_a_rule() {
    assert_parses("let SWAY: i8[1296] = [for i in 0..1296: sway_at(i)]\n");
}

#[test]
fn a_var_may_be_filled_by_a_rule() {
    assert_parses("var grid: u8[144] = [for i in 0..144: 0]\n");
}

#[test]
fn the_bounds_may_be_expressions() {
    assert_parses("let T: u8[8] = [for k in N - 8..N: k * 2 + 1]\n");
}

#[test]
fn a_line_break_may_come_before_the_bracket() {
    assert_parses("let T: u8[4] = [for i in 0..4: f(i)\n]\n");
}

#[test]
fn a_rule_may_nest_and_stand_as_an_argument() {
    assert_parses("let T: u8[2][2] = [for i in 0..2: [for j in 0..2: i + j]]\n");
    assert_parses("proc p() {\n  paint([for i in 0..4: 0])\n}\n");
}

#[test]
fn a_listed_literal_still_parses() {
    assert_parses("let T: u8[3] = [1, 2, 3]\nlet E: u8[0] = []\n");
}

// ---- the view -----------------------------------------------------------------

#[test]
fn a_rule_reads_its_name_bounds_and_body() {
    let p = parse("t.ldh", "let T: u8[8] = [for k in 2..10: k * 2]\n");
    let file = p.file();
    let decl = file.items().next().unwrap().binding().unwrap();
    let Some(Expr::Rule(r)) = decl.init() else {
        panic!("not a rule")
    };
    assert_eq!(r.name().unwrap().text, "k");
    assert_eq!(r.from().unwrap().syntax().text(), "2");
    assert_eq!(r.to().unwrap().syntax().text(), "10");
    assert_eq!(r.body().unwrap().syntax().text(), "k * 2");
}

// ---- refused ------------------------------------------------------------------

#[test]
fn an_inclusive_range_is_refused() {
    assert_error_at(
        "let T: u8[5] = [for i in 0..=4: i]\n",
        Code::Syntax,
        (1, 27),
    );
}

#[test]
fn a_rule_without_its_colon_is_refused() {
    assert_error_at("let T: u8[4] = [for i in 0..4 i]\n", Code::Syntax, (1, 31));
}

#[test]
fn a_rule_without_in_is_refused() {
    assert_error_at("let T: u8[4] = [for i 0..4: i]\n", Code::Syntax, (1, 23));
}

#[test]
fn a_rule_over_an_array_is_refused() {
    assert_error_at("let T: u8[4] = [for x in xs: x]\n", Code::Syntax, (1, 28));
}

#[test]
fn a_rule_binds_one_name_not_a_pattern() {
    assert_error_at(
        "let T: u8[4] = [for (a, b) in 0..4: a]\n",
        Code::Syntax,
        (1, 21),
    );
}

#[test]
fn a_rule_needs_its_expression() {
    assert_error_at("let T: u8[4] = [for i in 0..4: ]\n", Code::Syntax, (1, 32));
}
