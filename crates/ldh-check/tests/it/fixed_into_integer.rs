//! A fixed-point value where an integer is expected is D-TYPE-MISMATCH
//! (rulings ▸ Forty-seventh round 12, question 213): `as` from `fx` or `px`
//! to an integer floors (04 §6), so the remedy names both conversions and
//! the suggestion (08 ▸ Style guide 5, never an automatic fix) rounds; a
//! fixed-point literal's remedy is to write an integer.

use ldh_diag::{Code, Diagnostic};

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var f: fx = 1.5
var p: px = 2.0
var n: u8 = 0
var w: i16 = 0
";

/// `body` inside a proc after the globals.
fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// The one diagnostic of `src`, as `CODE: message | remedy`.
fn only(src: &str) -> (String, Diagnostic) {
    let ds = checked(src);
    assert_eq!(ds.len(), 1, "{src}\n{ds:#?}");
    let d = ds.into_iter().next().unwrap();
    let line = format!(
        "{}: {} | {}",
        d.code.name(),
        d.message,
        d.remedy.clone().unwrap_or_default()
    );
    (line, d)
}

/// The suggestion's replacement text, if it has one; never a fix.
fn suggested(d: &Diagnostic) -> Option<&str> {
    assert!(d.fixes.is_empty(), "a suggestion, not a fix: {d:#?}");
    assert!(d.suggestions.len() <= 1);
    d.suggestions.first().map(|e| e.replacement.as_str())
}

// ---- a typed fixed-point value: both conversions, a rounding suggestion ----

#[test]
fn an_fx_assigned_to_a_u8_var() {
    let (line, d) = only(&in_proc("  n = f\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in var n, found fx (f) \
         | write round(f) as u8, or f as u8 to floor"
    );
    assert_eq!(suggested(&d), Some("round(f) as u8"));
    assert_eq!(d.code, Code::TypeMismatch);
}

#[test]
fn a_px_bound_to_a_typed_local() {
    let (line, d) = only(&in_proc("  let q: i16 = p\n  w = q\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected i16 in local q, found px (p) \
         | write round(p) as i16, or p as i16 to floor"
    );
    assert_eq!(suggested(&d), Some("round(p) as i16"));
}

#[test]
fn an_fx_passed_for_a_u8_parameter() {
    let src = format!("{DECLS}proc take(a: u8) {{ n = a }}\nproc go() {{\n  take(f)\n}}\n");
    let (line, d) = only(&src);
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in argument a of take, found fx (f) \
         | write round(f) as u8, or f as u8 to floor"
    );
    assert_eq!(suggested(&d), Some("round(f) as u8"));
}

#[test]
fn an_fx_returned_from_a_u8_fn() {
    let src = format!("{DECLS}fn give() -> u8 {{ return f }}\n");
    let (line, d) = only(&src);
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in return of give, found fx (f) \
         | write round(f) as u8, or f as u8 to floor"
    );
    assert_eq!(suggested(&d), Some("round(f) as u8"));
}

#[test]
fn an_fx_expression_is_rounded_whole() {
    let (line, d) = only(&in_proc("  n = f * 2\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in var n, found fx (f * 2) \
         | write round(f * 2) as u8, or (f * 2) as u8 to floor"
    );
    assert_eq!(suggested(&d), Some("round(f * 2) as u8"));
}

#[test]
fn a_proc_result_gets_the_remedy_and_no_suggestion() {
    // A proc call stands only as a whole right-hand side (03 ▸ Callables),
    // so `round(pf())` would be D-PROC-IN-EXPRESSION.
    let src = format!("{DECLS}proc pf() -> fx {{ return f }}\nproc go() {{\n  n = pf()\n}}\n");
    let (line, d) = only(&src);
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in var n, found fx (pf()) \
         | keep pf() in an fx local, then write round(v) as u8, or v as u8 to floor"
    );
    assert_eq!(suggested(&d), None);
}

// ---- a fixed-point literal: write an integer --------------------------------

#[test]
fn a_fixed_literal_bound_to_a_u8_local() {
    let (line, d) = only(&in_proc("  let k: u8 = 1.5\n  n = k\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in local k, found fx (1.5) \
         | write an integer: 1.5 rounds to 2"
    );
    assert_eq!(suggested(&d), None);
}

#[test]
fn a_negative_fixed_literal_rounds_away_from_zero() {
    let (line, _) = only(&in_proc("  w = -2.5\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected i16 in var w, found fx (-2.5) \
         | write an integer: -2.5 rounds to -3"
    );
}

#[test]
fn a_fixed_literal_given_to_a_literal_only_local() {
    // Question 202: no promotion across kinds, so `speed` stays a `u8`.
    let (line, _) = only(&in_proc("  var speed = 0\n  speed = 1.5\n  n = speed\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in local speed, found fx (1.5) \
         | write an integer: 1.5 rounds to 2"
    );
}

#[test]
fn a_fixed_literal_field_default() {
    let (line, _) = only("record R { a: u8 = 0.5 }\n");
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in field a, found fx (0.5) \
         | write an integer: 0.5 rounds to 1"
    );
}

#[test]
fn a_fixed_literal_table_cell() {
    let (line, _) =
        only("record R { a: u8 = 0, b: u8 = 0 }\ntable rows: R (a, b) { ONE: 1.5 2 }\n");
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in column a of rows, found fx (1.5) \
         | write an integer: 1.5 rounds to 2"
    );
}

#[test]
fn a_negative_fixed_literal_table_cell() {
    let (line, _) = only("record R { a: i8 = 0 }\ntable rows: R (a) { ONE: -0.25 }\n");
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected i8 in column a of rows, found fx (-0.25) \
         | write an integer: -0.25 rounds to 0"
    );
}

// ---- what stays legal -------------------------------------------------------

#[test]
fn the_written_conversions_and_fixed_places_check_clean() {
    let src = in_proc(
        "  n = round(f) as u8\n  n = f as u8\n  let g: fx = f\n  let q: px = p\n  \
         var c: fx = 0\n  c = 1.5\n  n = 2\n",
    );
    assert_eq!(checked(&src), Vec::new(), "{src}");
}

#[test]
fn integer_and_fixed_table_cells_check_clean() {
    let src =
        "record R { a: u8 = 0, v: fx = 0 }\ntable rows: R (a, v) { ONE: 1 1.5\n TWO: 2 -3 }\n";
    assert_eq!(checked(src), Vec::new());
}

// ---- compound assignment: D-MIXED-TYPES, with this remedy ------------------
// `n += f` is `n = n + f` (rulings ▸ Fifty-second round 4 (7)), refused by
// the hard line before this leaf; its remedy cast the value with `as`,
// which floors, so `n += 0.5 as u8` checked clean and added 0 (review rv36
// F6).

#[test]
fn a_compound_assignment_of_an_fx_names_both_conversions() {
    let (line, d) = only(&in_proc("  n += f\n"));
    assert_eq!(
        line,
        "D-MIXED-TYPES: n += f mixes u8 n with fx f; two numbers that meet are one type \
         | write n += round(f) as u8, or n += f as u8 to floor"
    );
    assert!(d.fixes.is_empty() && d.suggestions.is_empty());
}

#[test]
fn a_compound_assignment_of_an_fx_operation_parenthesizes_the_floor() {
    let (line, _) = only(&in_proc("  n -= f * 2\n"));
    assert!(
        line.ends_with("| write n -= round(f * 2) as u8, or n -= (f * 2) as u8 to floor"),
        "{line}"
    );
}

#[test]
fn a_compound_assignment_of_a_fixed_literal_writes_an_integer() {
    let (line, _) = only(&in_proc("  n += 0.5\n"));
    assert!(
        line.ends_with("| write an integer: 0.5 rounds to 1"),
        "{line}"
    );
    let (line, _) = only(&in_proc("  n +%= 1.5\n"));
    assert!(
        line.ends_with("| write an integer: 1.5 rounds to 2"),
        "{line}"
    );
}

#[test]
fn an_if_expression_with_a_fixed_arm() {
    // Green on first run (review rv36 S3): check_arms judges each arm as
    // check_value judges a value alone, so the arm meets this leaf's rule.
    let (line, _) = only(&in_proc("  n = if n > 1 { 1.5 } else { 1 }\n"));
    assert_eq!(
        line,
        "D-TYPE-MISMATCH: expected u8 in var n, found fx (1.5) \
         | write an integer: 1.5 rounds to 2"
    );
}
