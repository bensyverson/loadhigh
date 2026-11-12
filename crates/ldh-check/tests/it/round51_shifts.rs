//! Rulings ▸ Fifty-first round 7: a literal shifted by a count that is no
//! constant must have its type written, `(255 as u8) << c`, never taken
//! from its context. `255 << c` is D-ANNOTATION-NEEDED at the literal, its
//! remedy writing the smallest type the literal fits and saying that bits
//! shifted past that type's width are dropped. Two literals stay exact, and
//! so does a literal shifted by a constant the checker folds; a typed left
//! operand, a typed constant and a literal-only local (a `u8` by 03 ▸
//! Inference) shift as typed values, with no diagnostic.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic's code and line.
fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

const GLOBALS: &str = "var g8: u8 = 0\nvar g16: u16 = 0\nvar g32: u32 = 0\nvar gi: i16 = 0\nvar f: fx = 0\nvar t: u8[4]\nlet SH: u8 = 3\nlet BIG: u8 = 70\nlet TONE: u8 = 1\nlet ONE = 1\n";

/// `body` inside `proc p(n: u8, s: i8)` after the globals; its first line
/// is 12.
fn in_proc(body: &str) -> String {
    format!("{GLOBALS}proc p(n: u8, s: i8) {{\n{body}}}\n")
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// The one diagnostic `body` draws is this rule's, and its remedy, written
/// in place of `shift`, checks clean.
#[track_caller]
fn remedy_checks(body: &str, shift: &str) {
    let got = report(&in_proc(body));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-ANNOTATION-NEEDED"), "{got:#?}");
    let remedy = got[0].split(" | ").nth(1).expect("a remedy");
    let written = remedy
        .strip_prefix("write the literal's type: ")
        .and_then(|r| r.split(';').next())
        .unwrap_or_else(|| panic!("{remedy}"));
    clean(&in_proc(&body.replacen(shift, written, 1)));
}

// ---- the refusal -----------------------------------------------------------------

#[test]
fn a_literal_shifted_by_a_variable_count_is_refused_with_its_type_to_write() {
    assert_eq!(
        report(&in_proc("  g8 = 255 << n\n")),
        [
            "D-ANNOTATION-NEEDED :12 the type of 255 is not known here: 255 << n shifts it by a count that is not a constant | write the literal's type: (255 as u8) << n; bits shifted past that type's width are dropped"
        ]
    );
    assert_eq!(
        report(&in_proc("  g8 = 200 >> n\n")),
        [
            "D-ANNOTATION-NEEDED :12 the type of 200 is not known here: 200 >> n shifts it by a count that is not a constant | write the literal's type: (200 as u8) >> n; bits shifted past that type's width are dropped"
        ]
    );
}

/// Each shift goes straight into a place, so since rulings ▸ Fifty-second
/// round 5 the remedy names the place's type, which `-1` into an `i16`
/// shows (it named the smallest, `i8`); the smallest type is
/// rv30_probes.rs's, under a `*`.
#[test]
fn the_remedy_names_the_places_type() {
    let remedy = |body: &str| {
        let got = report(&in_proc(body));
        assert_eq!(got.len(), 1, "{got:#?}");
        got[0].split(" | ").nth(1).unwrap().to_owned()
    };
    assert!(remedy("  g16 = 300 << n\n").contains("(300 as u16) << n"));
    assert!(remedy("  g32 = 70000 << n\n").contains("(70000 as u32) << n"));
    assert!(remedy("  gi = -1 << n\n").contains("(-1 as i16) << n"));
    assert!(remedy("  gi = -200 >> n\n").contains("(-200 as i16) >> n"));
    assert!(remedy("  g8 = 0x11 << n\n").contains("(0x11 as u8) << n"));
}

#[test]
fn each_remedy_checks_once_written() {
    remedy_checks("  g8 = 255 << n\n", "255 << n");
    remedy_checks("  g8 = 200 >> n\n", "200 >> n");
    remedy_checks("  g16 = 300 << n\n", "300 << n");
    remedy_checks("  g32 = 70000 << n\n", "70000 << n");
    remedy_checks("  gi = -1 << n\n", "-1 << n");
    remedy_checks("  gi = -200 >> n\n", "-200 >> n");
    remedy_checks("  g8 = (1 + 2) << n\n", "(1 + 2) << n");
    remedy_checks("  g8 = ONE << n\n", "ONE << n");
    remedy_checks("  f = 1.5 << n\n", "1.5 << n");
}

/// A literal-only expression on the left is a literal: parenthesized,
/// negated, folded, or an untyped top-level `let` of literals (whose uses
/// are its literal, as in the interpreter: question 380).
#[test]
fn a_literal_only_left_operand_is_refused_as_a_literal_is() {
    for (body, name) in [
        ("  g8 = (1) << n\n", "(1)"),
        ("  g8 = (1 + 2) << n\n", "(1 + 2)"),
        ("  gi = -1 << n\n", "-1"),
        ("  g8 = ONE << n\n", "ONE"),
        ("  f = 1.5 << n\n", "1.5"),
    ] {
        let got = report(&in_proc(body));
        assert_eq!(got.len(), 1, "{body}: {got:#?}");
        assert!(
            got[0].starts_with(&format!(
                "D-ANNOTATION-NEEDED :12 the type of {name} is not known here: "
            )),
            "{body}: {got:#?}"
        );
    }
}

/// One mistake, one diagnostic: the shift's type is Unknown after it, so
/// no place downstream reports a second.
#[test]
fn nothing_downstream_reports_the_shift_again() {
    for body in [
        "  let a: u8 = 1 << n\n  g8 = a\n",
        "  g8 = (1 << n) + g8\n",
        "  g8 = q(1 << n)\n",
        "  if (1 << n) == g8 {\n    g8 = 0\n  }\n",
        "  let b: bool = (1 << n) > 3\n  if b {\n    g8 = 0\n  }\n",
        "  g8 = t[1 << n]\n",
        "  g16 = (1 << n) * 300\n",
    ] {
        let src = format!("{}fn q(v: u8) -> u8 {{\n  return v\n}}\n", in_proc(body));
        assert_eq!(codes(&src), ["D-ANNOTATION-NEEDED :12"], "{body}");
    }
    let wait = format!("{GLOBALS}scene S {{\n  wait 1 << g8\n  loop {{ yield }}\n}}\n");
    assert_eq!(codes(&wait), ["D-ANNOTATION-NEEDED :12"]);
}

/// A signed count is its own mistake (D-TYPE-MISMATCH, leaf 6NHnRu), so a
/// literal shifted by one draws both.
#[test]
fn a_literal_shifted_by_a_signed_count_draws_both_rules() {
    assert_eq!(
        codes(&in_proc("  g8 = 1 << s\n")),
        ["D-ANNOTATION-NEEDED :12", "D-TYPE-MISMATCH :12"]
    );
}

// ---- the legal neighbors ---------------------------------------------------------

#[test]
fn a_literal_with_its_type_written_shifts_as_that_type() {
    clean(&in_proc("  g8 = (1 as u8) << n\n  g8 = (200 as u8) >> n\n"));
    assert_eq!(
        report(&in_proc("  let b: bool = (1 as u8) << n\n")),
        [
            "D-TYPE-MISMATCH :12 expected bool in local b, found u8 ((1 as u8) << n) | write a value of bool, or change the declaration"
        ]
    );
}

#[test]
fn two_literals_and_a_folded_constant_count_stay_exact() {
    clean(&in_proc(
        "  g8 = 255 >> 1\n  g16 = 1 << 8\n  g8 = 1 << SH\n",
    ));
    // Folded exactly, so the value is a literal: 8 fits a u8, 256 does not.
    assert_eq!(
        codes(&in_proc("  let b: bool = 1 << SH\n")),
        ["D-TYPE-MISMATCH :12"]
    );
    assert!(report(&in_proc("  let b: bool = 1 << SH\n"))[0].contains("found 8 (1 << SH)"));
    assert_eq!(
        codes(&in_proc("  g8 = 32 << SH\n")),
        ["D-LITERAL-RANGE :12"]
    );
    // Past 64 bits, as two literals are.
    assert_eq!(
        codes(&in_proc("  g8 = 1 << BIG\n")),
        ["D-LITERAL-RANGE :12"]
    );
}

#[test]
fn a_typed_constant_shifts_as_its_type() {
    clean(&in_proc("  g8 = TONE << n\n"));
    assert_eq!(
        report(&in_proc("  let b: bool = TONE << n\n")),
        [
            "D-TYPE-MISMATCH :12 expected bool in local b, found u8 (TONE << n) | write a value of bool, or change the declaration"
        ]
    );
}

/// 03 ▸ Inference: a literal-only local takes a type from its literals
/// (`u8` here) and is that type at every use, so it is a typed value.
#[test]
fn a_literal_only_local_shifts_as_its_inferred_type() {
    clean(&in_proc(
        "  var k = 1\n  g8 = k << n\n  k <<= n\n  var j = 200\n  j >>= n\n  g8 = j >> n\n  g8 = k + j\n",
    ));
    assert_eq!(
        report(&in_proc("  var k = 1\n  let b: bool = k << n\n  k = 2\n")),
        [
            "D-TYPE-MISMATCH :13 expected bool in local b, found u8 (k << n) | write a value of bool, or change the declaration"
        ]
    );
}

// ---- Fifty-first round 10: a fixed-point literal, whatever the count -----------

/// A fixed-point literal has no raw bits until it has a type, so a shift of
/// one is refused whatever the count (rulings ▸ Fifty-first round 10,
/// question 382), with the remedy a variable count gets.
#[test]
fn a_fixed_point_literal_shifted_by_a_constant_count_is_refused() {
    assert_eq!(
        report(&in_proc("  f = 1.5 << 2\n")),
        [
            "D-ANNOTATION-NEEDED :12 the type of 1.5 is not known here: 1.5 << 2 shifts a fixed-point literal, whose raw bits depend on its type | write the literal's type: (1.5 as fx) << 2; bits shifted past that type's width are dropped"
        ]
    );
    remedy_checks("  f = 1.5 << 2\n", "1.5 << 2");
    remedy_checks("  f = (0.5) >> SH\n", "(0.5) >> SH");
    remedy_checks("  f = -1.5 >> ONE\n", "-1.5 >> ONE");
    let got = report(&in_proc("  f = 200.0 >> 1\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("(200.0 as px) >> 1"), "{got:#?}");
}

/// A literal-only fixed-point local is a typed value (an `fx` by 03 ▸
/// Inference), so it shifts by any count with no diagnostic.
#[test]
fn a_fixed_point_literal_only_local_shifts_by_a_constant_count() {
    clean(&in_proc(
        "  var k = 1.5\n  k <<= 2\n  f = k << 1\n  f = k >> SH\n",
    ));
}

#[test]
fn a_compound_shift_of_a_typed_place_is_untouched() {
    clean(&in_proc(
        "  g8 <<= n\n  g16 >>= n\n  var x: u8 = 1\n  x <<= n\n  g8 = x\n",
    ));
}
