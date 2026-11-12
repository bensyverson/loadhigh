//! Rulings ▸ Twenty-ninth round, where ldh-check meets them: bitwise
//! operators on integers only (4, open question 50), the types of `min`,
//! `max`, `clamp` and `abs` (3, open question 47), and `rand`'s type (11,
//! open question 46).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// The one diagnostic `src` gets is D-TYPE-MISMATCH at `line:col` saying
/// `message`, with no fix.
#[track_caller]
fn mismatch(src: &str, line: u32, col: u32, message: &str) {
    let ds = diags(src);
    let got = names(src);
    assert_eq!(ds.len(), 1, "{got:#?}\n{src}");
    let d = &ds[0];
    assert_eq!(
        (
            d.code.name(),
            d.primary.line,
            d.primary.col,
            d.message.as_str()
        ),
        ("D-TYPE-MISMATCH", line, col, message),
        "{src}"
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

// ---- bitwise operators on integers only (ruling 4) --------------------------

#[test]
fn fx_and_fx_is_a_mismatch_at_the_left_operand() {
    mismatch(
        "fn f(a: fx, b: fx) -> u8 {\n  let m = a & b\n  return 0\n}\n",
        2,
        11,
        "expected an integer in operand of &, found fx (a)",
    );
}

#[test]
fn an_integer_with_px_is_a_mismatch_at_the_px_operand() {
    mismatch(
        "fn f(a: u8, b: px) -> u8 {\n  let m = a | b\n  return 0\n}\n",
        2,
        15,
        "expected an integer in operand of |, found px (b)",
    );
}

#[test]
fn bool_xor_bool_is_a_mismatch() {
    mismatch(
        "fn f(a: bool, b: bool) -> u8 {\n  let m = a ^ b\n  return 0\n}\n",
        2,
        11,
        "expected an integer in operand of ^, found bool (a)",
    );
}

#[test]
fn a_fixed_point_literal_operand_is_a_mismatch() {
    mismatch(
        "fn f(a: u8) -> u8 {\n  let m = a & 0.5\n  return 0\n}\n",
        2,
        15,
        "expected an integer in operand of &, found fx (0.5)",
    );
}

#[test]
fn not_on_fx_is_a_mismatch() {
    mismatch(
        "fn f(a: fx) -> u8 {\n  let m = ~a\n  return 0\n}\n",
        2,
        12,
        "expected an integer in operand of ~, found fx (a)",
    );
}

/// The hard line (rulings ▸ Fifty-second round 2): a bitwise operator
/// takes one integer type; two are D-MIXED-TYPES until cast.
#[test]
fn integers_keep_their_one_type() {
    clean("fn f(a: u8, b: u8) -> u8 {\n  return a & b\n}\n");
    assert_eq!(
        names("fn f(a: u8, b: i8) -> i16 {\n  return a | b\n}\n"),
        ["D-MIXED-TYPES :2:10 a | b mixes u8 a with i8 b; two numbers that meet are one type"]
    );
    clean("fn f(a: u8, b: i8) -> i16 {\n  return (a as i16) | (b as i16)\n}\n");
    clean("fn f(a: u8) -> u8 {\n  return ~a ^ 7\n}\n");
    clean("fn f(a: fx) -> i16 {\n  return (a as i16) & 7\n}\n");
}

// ---- a manifest target this ldh does not build (ruling 5) -------------------

#[test]
fn an_unknown_manifest_target_is_refused_at_its_value() {
    let src = "game Demo { target: nes, edition: 1 }\nvar count: u8 = 0\n";
    let ds = diags(src);
    let got = names(src);
    assert_eq!(ds.len(), 1, "{got:#?}");
    let d = &ds[0];
    assert_eq!(
        (
            d.code.name(),
            d.primary.line,
            d.primary.col,
            d.message.as_str()
        ),
        (
            "D-UNKNOWN-TARGET",
            1,
            21,
            "game Demo: nes is not a target this ldh builds"
        )
    );
    assert_eq!(d.remedy.as_deref(), Some("use a target name: dmg"));
    assert_eq!(d.item.as_deref(), Some("game Demo"));
    clean("game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\n");
}

// ---- min, max, clamp, abs (ruling 3) -----------------------------------------

#[test]
fn clamp_takes_one_type_and_abs_its_operands() {
    // The hard line (rulings ▸ Fifty-second round 2): clamp's arguments are
    // one type.
    assert_eq!(
        names("fn f(v: i8, lo: i8, hi: u8) -> i16 {\n  return clamp(v, lo, hi)\n}\n"),
        [
            "D-MIXED-TYPES :2:10 clamp(v, lo, hi) mixes i8 v with u8 hi; two numbers that meet are one type"
        ]
    );
    clean(
        "fn f(v: i8, lo: i8, hi: u8) -> i16 {\n  return clamp(v as i16, lo as i16, hi as i16)\n}\n",
    );
    let got = names("fn f(v: i8) -> u8 {\n  let a: u8 = abs(v)\n  return a\n}\n");
    assert!(got.iter().any(|d| d.starts_with("D-NARROWING")), "{got:#?}");
}

// ---- rand (ruling 11) ---------------------------------------------------------

#[test]
fn rand_with_a_typed_bound_takes_the_bounds_common_type() {
    clean("proc f(len: u8) -> u8 {\n  let x: u8 = rand(0, len)\n  return x\n}\n");
    let got = names("proc f(len: u16) -> u8 {\n  let x: u8 = rand(0, len)\n  return x\n}\n");
    assert!(
        got.iter().any(|d| d.starts_with("D-NARROWING :2:3")),
        "{got:#?}"
    );
}

#[test]
fn rand_of_literals_takes_its_expected_type() {
    clean("proc f() -> i8 {\n  let x: i8 = rand(-1, 1)\n  return x\n}\n");
    let got = names("proc f() -> u8 {\n  let x: u8 = rand(0, 300)\n  return x\n}\n");
    assert!(
        got.iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "{got:#?}"
    );
}

#[test]
fn rand_of_literals_with_no_context_is_typed_as_a_literal_is() {
    // Thirty-third round 2: with no expected type, rand on two bare
    // literals is typed as a bare literal is, and a use as a value never
    // promotes such a local (rulings ▸ Forty-sixth round 6, question 201):
    // `r` is a `u8`, so storing it in an i8 is D-NARROWING. This pinned it
    // clean before that ruling.
    let got = names("proc f() -> i8 {\n  let r = rand(0, 1)\n  let z: i8 = r\n  return z\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-NARROWING :3:3 assigning u8 (r) to i8 local z loses bits"),
        "{got:#?}"
    );
}

#[test]
fn rand_of_a_negative_literal_with_no_context_is_not_range_checked() {
    // Thirty-third round 2: no range check against u8 with no expected
    // type, so a random step of -1 or 1 is clean.
    let got = names("proc f() {\n  let r = rand(-1, 1)\n}\n");
    assert!(got.is_empty(), "{got:#?}");
}
