//! Literal-only locals under rulings ▸ Forty-eighth round 1, 19 and 24
//! (questions 210 and 211): a type the cap makes fit, a use before the
//! assignment that widens the local, and `&x` against an `inout`.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var g: u32 = 0
proc twice(inout x: u16) {
  x = x + x
}
proc bump(inout x: u8) {
  x += 1
}
";

/// `body` inside `proc q() { … }`, after DECLS; the body's first line is 11.
fn in_proc(body: &str) -> String {
    format!("{DECLS}proc q() {{\n{body}}}\n")
}

/// What a `let b: bool = x` says `x` is, one per such line.
fn found(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter_map(|d| {
            let rest = d.strip_prefix("D-TYPE-MISMATCH: expected bool in local ")?;
            Some(rest.split_once(", found ")?.1.to_owned())
        })
        .collect()
}

/// The one diagnostic's remedy, which must be the only one.
fn only_remedy(src: &str) -> String {
    let ds = checked(src);
    assert_eq!(ds.len(), 1, "{:#?}", all(src));
    ds[0].remedy.clone().unwrap_or_default()
}

// ---- item 24: a type the cap makes fit -------------------------------------------

/// `k * 2` widens at every width (u8 to u16, u16 to u32), and `u32` holds
/// it only because nothing is wider: the local must be annotated.
#[test]
fn a_product_step_that_fits_only_by_the_cap_needs_a_type() {
    let src = in_proc("  var k = 1\n  k = k * 2\n");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-ANNOTATION-NEEDED: the type of k is not known here: ")
            && got[0].ends_with(":11"),
        "{got:#?}"
    );
}

/// The remedy, followed, checks clean: the literal's own type, and the
/// step as a compound assignment, which computes in the place's type.
#[test]
fn the_cap_remedy_checks_clean_when_followed() {
    let src = in_proc("  var k = 1\n  k = k * 2\n");
    let remedy = only_remedy(&src);
    assert_eq!(
        remedy,
        "write the type: var k: u8 = 1, and write k = k * 2 as k *= 2"
    );
    clean(&in_proc("  var k: u8 = 1\n  k *= 2\n"));
}

/// A step with the local on the right of a product rewrites the same way.
#[test]
fn a_step_with_the_local_on_the_right_rewrites_to_a_compound() {
    let src = in_proc("  var k = 1\n  k = 2 * k\n");
    assert_eq!(
        only_remedy(&src),
        "write the type: var k: u8 = 1, and write k = 2 * k as k *= 2"
    );
}

/// A step no compound assignment writes (`k * 2 + 1`) gets the type it
/// would have had, now written, which checks clean.
#[test]
fn a_step_with_no_compound_form_names_the_capped_type() {
    let src = in_proc("  var k = 1\n  k = k * 2 + 1\n");
    assert_eq!(only_remedy(&src), "write the type: var k: u32 = 1");
    clean(&in_proc("  var k: u32 = 1\n  k = k * 2 + 1\n"));
}

/// `k * k` is `k *= k`, which checks clean in the literal's type.
#[test]
fn a_square_rewrites_to_a_compound_too() {
    let src = in_proc("  var k = 1\n  k = k * k\n");
    assert_eq!(
        only_remedy(&src),
        "write the type: var k: u8 = 1, and write k = k * k as k *= k"
    );
    clean(&in_proc("  var k: u8 = 1\n  k *= k\n"));
}

/// A sum does not widen, so a local whose literal needs a `u32` is one,
/// as before (a pin: the cap is the product's, not the width's).
#[test]
fn pin_a_u32_local_stepped_by_a_sum_is_a_u32() {
    let src = in_proc("  var k = 70000\n  k = k + 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u32 (k) :13"]);
}

/// A local whose literal needs a `u32` and that is multiplied fits only by
/// the cap too.
#[test]
fn a_u32_local_multiplied_needs_a_type() {
    let src = in_proc("  var k = 70000\n  k = k * 2\n");
    assert_eq!(
        only_remedy(&src),
        "write the type: var k: u32 = 70000, and write k = k * 2 as k *= 2"
    );
}

// ---- item 19: a use before the widening assignment --------------------------------

#[test]
fn a_use_before_the_widening_assignment_needs_a_type() {
    let src = in_proc("  var c = 0\n  n = c\n  c = w\n");
    assert_eq!(
        all(&src),
        [
            "D-ANNOTATION-NEEDED: the type of c is not known here: c is used before c = w makes it u16 :11"
        ]
    );
    assert_eq!(only_remedy(&src), "write the type: var c: u16 = 0");
}

/// Followed, the remedy shows the narrowing the use was hiding.
#[test]
fn pin_the_use_before_remedy_shows_the_narrowing_when_followed() {
    let src = in_proc("  var c: u16 = 0\n  n = c\n  c = w\n");
    assert_eq!(
        all(&src),
        ["D-NARROWING: assigning u16 (c) to u8 var n loses bits :12"]
    );
}

/// In a loop the use is before the assignment in source order, and on the
/// second pass it would narrow silently: source order is the test.
#[test]
fn a_use_before_the_widening_assignment_in_a_loop_needs_a_type() {
    let src = format!(
        "{DECLS}scene S {{\n  var c = 0\n  loop {{\n    n = c\n    c = w\n    wait 1\n  }}\n}}\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-ANNOTATION-NEEDED: the type of c"),
        "{got:#?}"
    );
}

/// Two uses before the assignment are one cause, reported once.
#[test]
fn two_uses_before_report_once() {
    let src = in_proc("  var c = 0\n  n = c\n  n = c + 1\n  c = w\n");
    assert_eq!(all(&src).len(), 1, "{:#?}", all(&src));
}

/// A use after the widening assignment is typed as before (a pin).
#[test]
fn pin_a_use_after_the_widening_assignment_is_typed() {
    let src = in_proc("  var c = 0\n  c = w\n  let b: bool = c\n");
    assert_eq!(found(&src), ["u16 (c) :13"]);
}

/// A use before an assignment that keeps the literal's type is clean.
#[test]
fn pin_a_use_before_an_assignment_that_does_not_widen_is_clean() {
    clean(&in_proc("  var c = 0\n  n = c\n  c = n\n"));
}

// ---- item 1: `&x` against an `inout` -----------------------------------------------

#[test]
fn a_ref_argument_types_the_local_as_an_assignment_does() {
    let src = in_proc("  var e = 0\n  twice(&e)\n  let b: bool = e\n");
    assert_eq!(found(&src), ["u16 (e) :13"]);
}

#[test]
fn a_ref_argument_of_the_literals_type_keeps_it() {
    let src = in_proc("  var e = 0\n  bump(&e)\n  let b: bool = e\n");
    assert_eq!(found(&src), ["u8 (e) :13"]);
}

/// The literals join the parameter's type: `-1` and a `u16` need an `i32`.
#[test]
fn a_ref_argument_joins_the_literals() {
    let src = in_proc("  var e = -1\n  twice(&e)\n  let b: bool = e\n");
    assert_eq!(found(&src), ["i32 (e) :13"]);
}

/// A use before `&e` widens it is item 19's case too.
#[test]
fn a_use_before_a_widening_ref_argument_needs_a_type() {
    let src = in_proc("  var e = 0\n  n = e\n  twice(&e)\n");
    assert_eq!(
        all(&src),
        [
            "D-ANNOTATION-NEEDED: the type of e is not known here: e is used before passing &e to twice makes it u16 :11"
        ]
    );
}
