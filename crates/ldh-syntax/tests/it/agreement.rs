//! Programs on which the parser once disagreed with the Lark grammar,
//! `scripts/ldh.lark`, retired on 2026-11-12 (the review of c1e312f): each
//! verdict here was Lark's, and is now the parser's own rule.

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

/// A list is `"{" (m (TERM m)*)? TERM? "}"`: a TERM may stand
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

/// After a ring's `INT`, only `>` can come, so `>=` there reads as `>`
/// then `=`.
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

// ---- The review of 2b6a206: first code and position --------------------

/// The first error as `(code, line, column)`, or None where it accepts.
fn first_error(src: &str) -> Option<(&'static str, u32, u32)> {
    check("t.ldh", src)
        .errors()
        .first()
        .map(|d| (d.code.name(), d.primary.line, d.primary.col))
}

/// `power_cycle` takes nothing, so an error at the token after it is not
/// the word written as a name: the statement was complete.
#[test]
fn an_error_after_a_complete_power_cycle_is_not_keyword_as_name() {
    for (src, at) in [
        ("test t \"x\" {\n  power_cycle\n  )\n}\n", (3, 3)),
        ("test t \"x\" {\n  power_cycle\n  (3)\n}\n", (3, 3)),
        ("test t \"x\" {\n  power_cycle; )\n}\n", (2, 16)),
        ("test t \"x\" {\n  power_cycle\n;", (3, 2)),
    ] {
        assert_eq!(
            first_error(src),
            Some(("D-SYNTAX", at.0, at.1)),
            "{src:?}: {:?}",
            error_texts(src)
        );
    }
}

/// A frame list recovery broke is not counted: the item gets only its
/// syntax error.
#[test]
fn a_broken_animtiles_item_gets_only_its_syntax_error() {
    for src in [
        "animtiles w (a1, a2) (b1 b2) every 4\n",
        "animtiles w (a1, a2) (b1 b1, b2) every 4\n",
    ] {
        let errors = error_texts(src);
        assert_eq!(first_error(src), Some(("D-SYNTAX", 1, 26)), "{errors:?}");
        assert!(
            errors.iter().all(|e| !e.starts_with("D-ANIMTILES")),
            "{errors:?}"
        );
    }
}

/// After `return` or `kill` an expression, and so a name, could stand, so a
/// reserved word there is a reserved name (found by the retired drift
/// guard against the Lark grammar).
#[test]
fn a_reserved_word_after_return_is_a_reserved_name() {
    for (src, col) in [
        ("fn f() -> u8 { return return }\n", 23),
        ("fn level() -> map { return spawn.map }\n", 28),
        ("proc f() { kill let }\n", 17),
    ] {
        assert_eq!(
            first_error(src),
            Some(("D-RESERVED-NAME", 1, col)),
            "{src:?}: {:?}",
            error_texts(src)
        );
    }
}

/// Where a list takes `TERM?` before its closer, the parser takes the TERM
/// and errs at the token after it (found by the retired drift guard).
#[test]
fn an_error_after_a_terminator_a_list_takes_is_at_the_next_token() {
    for (src, at) in [
        ("let L = [a, b\n, c]\n", (2, 1)),
        ("record R {\n  a: u8\n  b: u8,\n}\n", (3, 3)),
        ("protocol P { cell: Cell \n", (2, 1)),
        ("let x = f(a\n, b)\n", (2, 1)),
        // Guard: a parenthesized expression takes no TERM.
        ("let x = (1\n)\n", (1, 11)),
    ] {
        assert_eq!(
            first_error(src),
            Some(("D-SYNTAX", at.0, at.1)),
            "{src:?}: {:?}",
            error_texts(src)
        );
    }
}

/// An unclosed nest reports the end of the input once, not once per
/// level left open.
#[test]
fn the_end_of_the_input_is_reported_once() {
    let errors = error_texts("proc f() {\n  if x {\n    loop {\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    let deep = format!("proc f() {{\n{}\n", "if x {".repeat(1000));
    let errors = error_texts(&deep);
    assert_eq!(errors.len(), 2, "{:?}", &errors[..errors.len().min(4)]);
    assert!(errors[0].starts_with("D-NESTING-TOO-DEEP"), "{errors:?}");
}

/// The review's recovered trees, guarded: each reprints its source.
#[test]
fn recovered_trees_reprint_exactly() {
    for src in [
        "proc f() {\n  anim = 3\n  allow = 1\n}\n",
        "proc f() {\n  x = y.start\n  let = 1\n}\n",
        "proc f() { ) ) ) }\n}\n}\n",
        "actor A 8x8 {\n  anim: u8\n  on press = 1\n}\n",
        "proc f() {\n  x = \"unterminated\n  y = 1\n}\n",
        "proc f() {\n  x = 1 $ 2\n}\r\n// \r comment\n",
        "test t \"x\" {\n  power_cycle()\n  press = 1\n}\n",
        "enum E { fn x() { }, a }\n",
    ] {
        assert_eq!(check("t.ldh", src).reprint(), src);
    }
}

/// Every structural check skips an item broken just past its own tokens,
/// not only the frame-list one.
#[test]
fn no_structural_check_runs_on_an_item_broken_after_its_end() {
    assert_eq!(first_error("let x = map )\n"), Some(("D-SYNTAX", 1, 13)));
    assert_eq!(
        first_error("actor A 8x8 {\n  hud top 1\n} )\n"),
        Some(("D-SYNTAX", 3, 3))
    );
}

/// A number after `hud` or `messages` makes a malformed declaration, as a
/// word does, not the word written as a name.
#[test]
fn a_number_after_a_scene_declaration_word_is_a_malformed_declaration() {
    assert_eq!(
        first_error("scene S {\n  hud 2\n}\n"),
        Some(("D-SYNTAX", 2, 7))
    );
    assert_eq!(
        first_error("scene S {\n  messages 4\n}\n"),
        Some(("D-SYNTAX", 2, 12))
    );
}

/// `fn`, `proc` or `task` and a name where any member starts is a misplaced
/// callable, in a raster's body as in an actor's.
#[test]
fn a_callable_in_a_raster_body_is_not_top_level() {
    assert_eq!(
        first_error("raster r scroll.x {\n  lines 0..16: 0\n  fn x() { }\n}\n"),
        Some(("D-CALLABLE-NOT-TOP-LEVEL", 3, 3))
    );
    assert_eq!(
        first_error("raster r scroll.x {\n  lines 0..16: 0\nfn x()\n"),
        Some(("D-CALLABLE-NOT-TOP-LEVEL", 3, 1))
    );
    for (src, col) in [
        ("enum E { fn x }\n", 10),
        ("record R { fn x() }\n", 12),
        ("game G { proc x() { } }\n", 10),
    ] {
        assert_eq!(
            first_error(src),
            Some(("D-CALLABLE-NOT-TOP-LEVEL", 1, col)),
            "{src:?}: {:?}",
            error_texts(src)
        );
    }
}
