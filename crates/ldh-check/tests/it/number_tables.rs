//! The number rules ldh-check takes from ldh-tables, which owns them (04 ▸
//! 6; leaf `BrXUtN`): literal rounding, the common type, and `%`, which no
//! row defines on fixed point.

fn all(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn diags(src: &str) -> Vec<(String, u32, u32)> {
    all(src)
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.primary.col))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k)| c == code && *l == line && *k == col),
        "want {code} at {line}:{col}, got {got:?}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:?}");
}

#[track_caller]
fn message(src: &str, code: &str) -> String {
    all(src)
        .into_iter()
        .find(|d| d.code.name() == code)
        .unwrap_or_else(|| panic!("want {code}"))
        .message
}

// ---- literal rounding --------------------------------------------------------

/// Regression: fraction digits were cut at 15, so a 1 in the 16th place
/// read as exact.
#[test]
fn a_fraction_past_fifteen_digits_is_inexact() {
    let src = "var g: fx = 0.0000000000000001\n";
    expect(src, "W-INEXACT-LITERAL", 1, 13);
    assert_eq!(
        message(src, "W-INEXACT-LITERAL"),
        "0.0000000000000001 is not exact in fx; using 0.0 (0/256); neighbor 0.00390625 (1/256)"
    );
    expect(
        "var p: px = 1.00000000000000001\n",
        "W-INEXACT-LITERAL",
        1,
        13,
    );
    clean("var g: fx = 0.2500000000000000000\n");
}

#[test]
fn a_long_negative_fraction_names_signed_neighbors() {
    let src = "proc f() {\n  var v: fx = -0.00000000000000001\n}\n";
    assert_eq!(
        message(src, "W-INEXACT-LITERAL"),
        "-0.00000000000000001 is not exact in fx; using 0.0 (0/256); neighbor -0.00390625 (-1/256)"
    );
}

// ---- the common type ---------------------------------------------------------

/// 04 ▸ 6, the hard line (rulings ▸ Fifty-second round 1 and 2): `u8 * i8`
/// is two types meeting, and the cast to `i16` on both sides gives an `i16`
/// product, which an `i8` cannot hold.
#[test]
fn a_u8_times_an_i8_is_mixed_and_its_cast_product_is_i16() {
    expect(
        "proc f(a: u8, b: i8) {\n  let x: i16 = a * b\n}\n",
        "D-MIXED-TYPES",
        2,
        16,
    );
    clean("proc f(a: u8, b: i8) {\n  let x: i16 = (a as i16) * (b as i16)\n}\n");
    expect(
        "proc f(a: u8, b: i8) {\n  var x: i8 = 0\n  x = (a as i16) * (b as i16)\n}\n",
        "D-NARROWING",
        3,
        3,
    );
}

// ---- `%` on fixed point --------------------------------------------------------

#[test]
fn a_fixed_point_operand_of_rem_is_a_type_mismatch() {
    let src = "proc f(a: fx, b: fx) {\n  let x: fx = a % b\n}\n";
    expect(src, "D-TYPE-MISMATCH", 2, 15);
    assert_eq!(
        message(src, "D-TYPE-MISMATCH"),
        "expected an integer in operand of %, found fx (a)"
    );
    expect(
        "proc f(a: fx) {\n  let x: fx = a % 2\n}\n",
        "D-TYPE-MISMATCH",
        2,
        15,
    );
    expect(
        "proc f(n: i8, a: fx) {\n  let x: fx = n % a\n}\n",
        "D-TYPE-MISMATCH",
        2,
        19,
    );
    expect(
        "proc f(p: px) {\n  let x: px = p % 8\n}\n",
        "D-TYPE-MISMATCH",
        2,
        15,
    );
    expect(
        "proc f() {\n  let x: fx = 1.5 % 2\n}\n",
        "D-TYPE-MISMATCH",
        2,
        15,
    );
}

#[test]
fn rem_assigning_a_fixed_point_place_is_a_type_mismatch() {
    let src = "var v: fx = 1.0\nproc f() {\n  v %= 2\n}\n";
    expect(src, "D-TYPE-MISMATCH", 3, 3);
    assert_eq!(
        message(src, "D-TYPE-MISMATCH"),
        "expected an integer in operand of %=, found fx (v)"
    );
}

#[test]
fn rem_on_integers_and_other_fixed_point_operators_stay_clean() {
    // The hard line (rulings ▸ Fifty-second round 2): `%` takes one type.
    clean("proc f(n: u8, m: u16) {\n  let x: u16 = (n as u16) % m\n}\n");
    clean("var n: u8 = 7\nproc f() {\n  n %= 3\n}\n");
    clean("proc f(a: fx, b: fx) {\n  let x: fx = a / b\n  let y: fx = a * b\n}\n");
}
