//! Literal-only locals under rulings ▸ Forty-eighth round 1, 19 and 24
//! (questions 210 and 211): a type the cap makes fit (retired by the hard
//! line, rulings ▸ Fifty-second round 1), a use before the assignment that
//! widens the local, and `&x` against an `inout`.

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

// ---- item 24: the cap, retired by the hard line --------------------------------

/// Item 24 made a product step that fit only by the 32-bit cap need a
/// type; under the hard line (rulings ▸ Fifty-second round 1) `u8 * u8` is
/// a `u8`, so every product step keeps the literal's type, the local on
/// either side, squared, or under a further sum.
#[test]
fn a_product_step_keeps_the_literals_type() {
    for step in ["k * 2", "2 * k", "k * k", "k * 2 + 1"] {
        let src = in_proc(&format!("  var k = 1\n  k = {step}\n  let b: bool = k\n"));
        assert_eq!(found(&src), ["u8 (k) :13"], "{step}");
    }
}

/// A sum does not widen, so a local whose literal needs a `u32` is one,
/// as before (a pin).
#[test]
fn pin_a_u32_local_stepped_by_a_sum_is_a_u32() {
    let src = in_proc("  var k = 70000\n  k = k + 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u32 (k) :13"]);
}

/// A local whose literal needs a `u32` and that is multiplied stays a
/// `u32` (the hard line, rulings ▸ Fifty-second round 1; it needed a type
/// under item 24's cap).
#[test]
fn a_u32_local_multiplied_stays_a_u32() {
    let src = in_proc("  var k = 70000\n  k = k * 2\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u32 (k) :13"]);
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
