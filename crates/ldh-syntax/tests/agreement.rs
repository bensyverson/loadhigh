//! Programs on which the parser once disagreed with scripts/ldh.lark (the
//! review of c1e312f): each verdict here is Lark's, checked with
//! `ldh_grammar_check.check_code`.

use ldh_syntax::check;

fn error_texts(src: &str) -> Vec<String> {
    check("t.ldh", src)
        .errors()
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn assert_accepts(src: &str) {
    let errors = error_texts(src);
    assert!(errors.is_empty(), "{src:?}: {errors:?}");
}

fn assert_rejects(src: &str) {
    assert!(!error_texts(src).is_empty(), "{src:?} was accepted");
}

/// ldh.lark's lists are `"{" (m (TERM m)*)? TERM? "}"`: a TERM may stand
/// alone in an empty list, but never before the first member.
#[test]
fn a_terminator_may_not_open_a_list() {
    for src in [
        "proc f() {; x = 1\n}\n",
        "actor A 8x8 {; x: u8\n}\n",
        "scene S {; x = 1\n}\n",
        "test t \"x\" {; tick 1\n}\n",
        "raster R scroll.x {; lines 1..2: 3\n}\n",
        "table T: u8 (a) {; 1\n}\n",
    ] {
        assert_rejects(src);
    }
    for src in [
        "proc f() {;}\n",
        "proc f() {;\n}\n",
        "proc f() { x = 1;; y = 2 }\n",
        ";let x = 1\n",
    ] {
        assert_accepts(src);
    }
}

/// `match_stmt: "match" expr "{" (arm (_arm_sep arm)*)? _arm_sep? "}"`.
#[test]
fn match_separators_come_between_arms() {
    for src in [
        "proc f() {\n  match x {\n    , 1 => a\n  }\n}\n",
        "proc f() {\n  match x {;\n    1 => a\n  }\n}\n",
        "proc f() {\n  match x {\n    1 => a,, 2 => b\n  }\n}\n",
        "proc f() {\n  match x {\n    1 => a,; 2 => b\n  }\n}\n",
    ] {
        assert_rejects(src);
    }
    for src in [
        "proc f() {\n  match x {\n    1 => a,\n  }\n}\n",
        "proc f() {\n  match x {\n    1 => a;\n  }\n}\n",
        "proc f() {\n  match x {\n    1 => a,\n    2 => b\n  }\n}\n",
        "proc f() {\n  match x {\n  }\n}\n",
        "proc f() {\n  match x { , }\n}\n",
        "proc f() {\n  match x { ; }\n}\n",
    ] {
        assert_accepts(src);
    }
}

/// After a ring's `INT`, only `>` can come, so Lark's contextual lexer
/// reads `>=` there as `>` then `=`.
#[test]
fn a_ring_closer_splits_from_an_equals_sign() {
    assert_accepts("var r: ring<u8, 4>= x\n");
    assert_accepts("actor A 8x8 {\n  h: ring<u8, 4>= x\n}\n");
    let result = check("t.ldh", "var r: ring<u8, 4>= x\n");
    assert_eq!(result.reprint(), "var r: ring<u8, 4>= x\n");
    assert_accepts("let ok = a >= b\n");
    assert_rejects("var r: ring<u8, 4>>= x\n");
}

/// COLOR is `#` and 3 to 6 hex digits; `#1` and `#12` do not lex.
#[test]
fn a_short_color_is_rejected() {
    assert_rejects("palette P(#1)\n");
    assert_rejects("palette P(#12)\n");
    assert_rejects("palette P(#ab)\n");
    assert_accepts("palette P(#123)\n");
}

/// COMMENT is `//[^\n]*`: a lone carriage return is part of it.
#[test]
fn a_lone_carriage_return_stays_in_its_comment() {
    assert_accepts("// a\rb\nlet x = 1\n");
    assert_accepts("// a\r\nlet x = 1\r\n");
}
