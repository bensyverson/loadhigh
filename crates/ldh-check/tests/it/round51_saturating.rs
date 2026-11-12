//! Rulings ▸ Fifty-first round 9 (question 381): a saturating operation on
//! literals alone saturates in the smallest type both literals fit, the
//! type 03 ▸ Inference gives an untyped local of them: `250 +| 10` is a
//! `u8` (255), `0 -| 5` a `u8` (0), `-100 -| 100` an `i8` (-128). Beside a
//! typed operand, `250 +| c`, it takes that operand's type, as built.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

const GLOBALS: &str = "var g8: u8 = 0\nvar g16: u16 = 0\nvar gs: i8 = 0\nvar gi: i16 = 0\n";

/// `body` inside `proc p(c: u16)` after the globals; its first line is 6.
fn in_proc(body: &str) -> String {
    format!("{GLOBALS}proc p(c: u16) {{\n{body}}}\n")
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// The type the checker gives `e`, read from the D-TYPE-MISMATCH a `bool`
/// local of it draws.
#[track_caller]
fn type_of(e: &str) -> String {
    let got = report(&in_proc(&format!("  let b: bool = {e}\n")));
    assert_eq!(got.len(), 1, "{e}: {got:#?}");
    let found = got[0]
        .split("found ")
        .nth(1)
        .unwrap_or_else(|| panic!("{got:#?}"));
    found.split(" (").next().unwrap().to_owned()
}

#[test]
fn literals_alone_saturate_in_the_smallest_type_both_fit() {
    assert_eq!(type_of("250 +| 10"), "u8");
    assert_eq!(type_of("0 -| 5"), "u8");
    assert_eq!(type_of("-100 -| 100"), "i8");
    assert_eq!(type_of("300 +| 1"), "u16");
    assert_eq!(type_of("200 +| -1"), "i16");
}

#[test]
fn the_saturated_value_is_typed_where_it_is_stored() {
    clean(&in_proc(
        "  g8 = 250 +| 10\n  g8 = 0 -| 5\n  gs = -100 -| 100\n  gi = -100 -| 100\n  g16 = 250 +| 10\n",
    ));
    let got = report(&in_proc("  gs = 250 +| 10\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-NARROWING :6"), "{got:#?}");
}

/// As built before the ruling: beside a typed operand a literal takes its
/// type.
#[test]
fn beside_a_typed_operand_it_takes_that_type() {
    assert_eq!(type_of("250 +| c"), "u16");
}
