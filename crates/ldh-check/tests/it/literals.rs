//! Literal folding, fixed-point literals and the numeric built-ins: a
//! literal-only expression folds exactly where 04 §6 defines its value, and
//! is Unknown (no diagnostic) where it does not (03 ▸ Inference, rule 4).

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

fn local(ty: &str, init: &str) -> String {
    format!("proc f(n: u8) {{\n  let x: {ty} = {init}\n}}\n")
}

// ---- integer folding -------------------------------------------------------

#[test]
fn remainder_folds_with_the_dividends_sign() {
    clean(&local("u8", "300 % 256"));
    clean(&local("i8", "-300 % 256"));
}

#[test]
fn bitwise_operators_fold_exactly() {
    expect(&local("u8", "1 | 0x100"), "D-LITERAL-RANGE", 2, 15);
    clean(&local("u8", "0x1FF ^ 0x100"));
}

/// `~` on a literal folds exactly where no place gives it a type, as unary
/// minus does (review rv30 F1): `~0 & 0xFF` is -1 & 255, 255. Straight
/// into an integer place it flips within the place's type (rulings ▸
/// Fifty-second round 8; leaf `cWaVHn` folded it to -1 there too, a
/// D-LITERAL-RANGE into a `u8`): `~0` is 255 in a `u8` and 65,535 in a
/// `u16`, and a checked cast's type is such a place. A literal neither
/// it nor its complement fits is out of range: `~300` in a `u8`.
#[test]
fn complement_folds_exactly() {
    clean(&local("u8", "~0"));
    clean(&local("u16", "~0"));
    clean(&local("u8", "(~0)"));
    clean(&local("u8", "~0 as u8"));
    clean(&local("u8", "~(-4)"));
    expect(&local("u8", "~300"), "D-LITERAL-RANGE", 2, 15);
    clean(&local("i8", "~0"));
    clean(&local("u8", "~0 & 0xFF"));
    clean(&local("i8", "~(1 + 1)"));
}

/// The value a complement flips to in its place's type is the value a
/// typed constant folds to (const_values.rs): `~0` in a `u8` is 255, so
/// `M - 255` is 0 and divides by zero (it was `M + 1`, wrapping to 0, which
/// the hard line refuses at the `let`, question 401).
#[test]
fn a_complement_in_a_typed_constant_flips_within_its_type() {
    expect(
        "let M: u8 = ~0\nlet Z: u8 = M - 255\nproc f(w: u8) {\n  let a: u8 = w / Z\n}\n",
        "D-DIVIDE-BY-ZERO",
        4,
        15,
    );
    clean("let M: u8 = ~0\nproc f(w: u8) {\n  let a: u8 = w / M\n}\n");
}

/// A division by a constant zero does not fold, and since leaf `RZoSi3`
/// is refused (rulings ▸ Fiftieth round 8; it was clean, the
/// interpreter's to stop at).
#[test]
fn division_by_zero_does_not_fold() {
    expect(&local("u8", "256 / 0"), "D-DIVIDE-BY-ZERO", 2, 15);
    expect(&local("u8", "256 % 0"), "D-DIVIDE-BY-ZERO", 2, 15);
}

/// Literals alone saturate in the smallest type both fit (rulings ▸
/// Fifty-first round 9), not in the context's: `200 +| 1` is a `u8`, which
/// an `i8` does not hold, and `300 -| 1` a `u16`. (This was clean, the sum
/// Unknown, while the bound was taken to be the context's type.)
#[test]
fn saturating_literals_take_the_smallest_type_both_fit() {
    expect(&local("i8", "200 +| 1"), "D-NARROWING", 2, 3);
    expect(&local("u8", "300 -| 1"), "D-NARROWING", 2, 3);
    clean(&local("u8", "200 +| 1"));
    clean(&local("u16", "300 -| 1"));
}

/// Literals no 32-bit type holds both of do not saturate in any type
/// (review rv32 F3: they were Unknown and clean, then stopped the run).
#[test]
fn saturating_literals_no_32_bit_type_holds_are_out_of_range() {
    expect(&local("u32", "5000000000 +| 1"), "D-LITERAL-RANGE", 2, 16);
    expect(&local("i32", "-1 +| 3000000000"), "D-LITERAL-RANGE", 2, 16);
    clean(&local("u32", "4294967295 +| 1"));
}

/// Saturating literals fold, in the smallest type both fit, so they are a
/// constant shift count (review rv32's SUSPECTED: `1 << (0 +| 3)` was
/// D-ANNOTATION-NEEDED), and a constant divisor: `250 +| 10` is 255, and
/// `0 -| 3` is 0.
#[test]
fn saturating_literals_fold_in_their_type() {
    clean(&local("u8", "1 << (0 +| 3)"));
    clean(&local("u8", "n / (250 +| 10)"));
    expect(&local("u8", "n / (0 -| 3)"), "D-DIVIDE-BY-ZERO", 2, 15);
    expect(
        "let M = 250 +| 10\nlet Z: u8 = M - 255\nproc f(w: u8) {\n  let a: u8 = w / Z\n}\n",
        "D-DIVIDE-BY-ZERO",
        4,
        15,
    );
}

/// It was Unknown and clean; since rulings ▸ Fifty-first round 7 its type
/// must be written (round51_shifts.rs), at the literal, column 15.
#[test]
fn a_literal_shifted_by_a_variable_must_have_its_type_written() {
    expect(&local("u8", "300 >> n"), "D-ANNOTATION-NEEDED", 2, 15);
    expect(&local("u8", "300 << n"), "D-ANNOTATION-NEEDED", 2, 15);
    clean(&local("u8", "((300 as u16) >> n) as u8"));
}

/// It does not fold, and since leaf `6NHnRu` (review rv28 F7) it is
/// D-LITERAL-RANGE at the count, as a negative count beside a typed
/// operand is; it was clean, typed nothing.
#[test]
fn a_negative_shift_count_does_not_fold() {
    for e in ["300 << -1", "300 >> -1"] {
        let got = diags(&local("u8", e));
        assert_eq!(got.len(), 1, "{e}: {got:?}");
        assert_eq!(got[0].0, "D-LITERAL-RANGE", "{e}");
    }
}

/// Since leaf `RZoSi3` such a shift is refused, as other literal
/// arithmetic past 64 bits is (rulings ▸ Fiftieth round 9; it was clean).
#[test]
fn a_shift_left_that_overflows_does_not_fold() {
    expect(&local("u8", "300 << 70"), "D-LITERAL-RANGE", 2, 15);
}

// ---- the numeric built-ins -------------------------------------------------

#[test]
fn max_and_clamp_of_literals_fold() {
    expect(&local("u8", "max(5, 300)"), "D-LITERAL-RANGE", 2, 15);
    clean(&local("u8", "clamp(300, 0, 255)"));
    clean(&local("u8", "clamp(-3, 0, 255) + 1"));
}

#[test]
fn abs_of_a_literal_folds() {
    expect(&local("i8", "abs(-128)"), "D-LITERAL-RANGE", 2, 15);
}

#[test]
fn min_takes_one_type_for_its_arguments() {
    // The hard line (rulings ▸ Fifty-second round 1 to 4): a literal beside
    // a u8 must fit u8, as for `+`.
    expect(
        "var hp: u8 = 0\nproc f() {\n  hp = min(hp, 300)\n}\n",
        "D-LITERAL-RANGE",
        3,
        16,
    );
    // u8 with i8 is two types meeting.
    expect(
        "var a: u8 = 0\nvar b: i8 = 0\nvar c: u8 = 0\nproc f() {\n  c = min(a, b)\n}\n",
        "D-MIXED-TYPES",
        5,
        7,
    );
}

// ---- fixed-point literals ----------------------------------------------------

#[test]
fn a_negative_inexact_literal_reports_signed_values() {
    let ds = all("proc f() {\n  var v: fx = -0.3\n}\n");
    let w = ds
        .iter()
        .find(|d| d.code.name() == "W-INEXACT-LITERAL")
        .expect("a W-INEXACT-LITERAL");
    assert_eq!(
        w.message,
        "-0.3 is not exact in fx; using -0.30078125 (-77/256); neighbor -0.296875 (-76/256)"
    );
    assert_eq!(w.fixes[0].replacement, "-0.30078125");
}

#[test]
fn px_literals_have_px_bounds() {
    clean("var p: px = -32768.0\nvar q: px = 32767.5\n");
    expect("var p: px = -32768.5\n", "D-LITERAL-RANGE", 1, 13);
    expect(
        "var p: px = 99999999999999999999999999.5\n",
        "D-LITERAL-RANGE",
        1,
        13,
    );
}
