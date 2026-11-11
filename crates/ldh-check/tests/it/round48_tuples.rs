//! Tuples and vectors under rulings ▸ Forty-eighth round 2 and 3
//! (questions 215 and 216): a tuple on either side of an operator takes the
//! other operand's type, `v2 ± v2` is a `v2` and `vel2 ± vel2` a `vel2`;
//! and a destructured tuple declares several locals, not a tuple.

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

/// What each `let b: bool = x` says `x` is.
fn found(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter_map(|d| {
            let rest = d.strip_prefix("D-TYPE-MISMATCH: expected bool in local ")?;
            Some(rest.split_once(", found ")?.1.to_owned())
        })
        .collect()
}

const DECLS: &str = "var at: v2 = (0, 0)
var sp: vel2 = (0, 0)
var n: u8 = 0
var d: Dir = .up
";

/// `body` inside `proc q() { … }`, after DECLS; its first line is 6.
fn in_proc(body: &str) -> String {
    format!("{DECLS}proc q() {{\n{body}}}\n")
}

// ---- item 2: tuple operands and vector sums ----------------------------------------

#[test]
fn a_v2_plus_a_tuple_is_a_v2() {
    let src = in_proc("  let b: bool = at + (4, -8)\n");
    assert_eq!(found(&src), ["v2 (at + (4, -8)) :6"]);
}

#[test]
fn a_tuple_on_the_left_takes_the_right_operands_type() {
    let src = in_proc("  let b: bool = (4, -8) + at\n  let c: bool = (0.5, 1) - sp\n");
    assert_eq!(
        found(&src),
        ["v2 ((4, -8) + at) :6", "vel2 ((0.5, 1) - sp) :7"]
    );
}

/// The left tuple's components are checked as the right operand's are.
#[test]
fn a_left_tuples_components_are_checked() {
    assert_eq!(
        all(&in_proc("  sp = (200, 0) + sp\n")),
        ["D-LITERAL-RANGE: 200 does not fit fx (max 127.996) in x of (200, 0) :6"]
    );
}

#[test]
fn a_left_tuple_of_three_components_is_a_mismatch() {
    assert_eq!(
        all(&in_proc("  at = (1, 2, 3) + at\n")),
        ["D-TYPE-MISMATCH: expected v2 in operand of +, found a tuple ((1, 2, 3)) :6"]
    );
}

#[test]
fn vector_sums_and_differences_keep_their_type() {
    let src = in_proc(
        "  let a: bool = at - at\n  let b: bool = sp + sp\n  let c: bool = at + sp\n  let e: bool = sp + at\n",
    );
    assert_eq!(
        found(&src),
        [
            "v2 (at - at) :6",
            "vel2 (sp + sp) :7",
            "v2 (at + sp) :8",
            "v2 (sp + at) :9"
        ]
    );
}

/// The corpus's forms check clean (a pin).
#[test]
fn pin_tuple_and_vector_arithmetic_into_vectors_checks_clean() {
    clean(&in_proc(
        "  at = at + (4, -8)\n  at = (4, -8) + at\n  at = at + sp\n  sp = sp - sp\n  at += (1, 0)\n",
    ));
}

/// 04 §6 row "`v2` or `vel2` with a scalar" is not built: a product or a
/// quotient of a vector stays untyped (question 302), so this is clean.
#[test]
fn pin_a_vector_times_a_scalar_is_untyped_until_question_302() {
    clean(&in_proc(
        "  let a: bool = at * 2\n  let b: bool = 2 * at\n  let c: bool = at / 2\n  let e: bool = d * 16\n",
    ));
}

// ---- item 3: a destructured tuple is several locals ---------------------------------

#[test]
fn a_destructured_tuple_of_literals_is_literal_only_locals() {
    let src = in_proc(
        "  let (a, b, c) = (1, -1, 300)\n  let x: bool = a\n  let y: bool = b\n  let z: bool = c\n",
    );
    assert_eq!(found(&src), ["u8 (a) :7", "i8 (b) :8", "u16 (c) :9"]);
}

/// `let (a, b) = (1, 2)` is two locals, not a tuple, so it needs no type.
#[test]
fn two_literals_destructured_are_two_locals() {
    let src = in_proc("  let (a, b) = (1, 2)\n  let x: bool = b\n");
    assert_eq!(found(&src), ["u8 (b) :7"]);
}

#[test]
fn each_binder_takes_its_components_type() {
    let src = in_proc(
        "  let (y, _) = (n, d)\n  let (p, q) = (at, 1.5)\n  let x: bool = y\n  let w: bool = p\n  let v: bool = q\n",
    );
    assert_eq!(found(&src), ["u8 (y) :8", "v2 (p) :9", "fx (q) :10"]);
}

/// A destructured tuple with a written `v2` or `vel2` stays a vector's
/// destructuring, and clean (a pin).
#[test]
fn pin_an_annotated_destructuring_is_clean() {
    clean(&in_proc(
        "  let (a, b): v2 = (1, 2)\n  let (c, e): vel2 = (0.5, 1)\n",
    ));
}
