use ldh_tables::*;

fn full(text: &str) -> Result<Literal, LiteralError> {
    fixed_literal(text, Scalar::Fx)
}

/// A literal's value and exactness; its neighbor has its own test.
fn ok(raw: i64, exact: bool) -> Result<(i64, bool), LiteralError> {
    Ok((raw, exact))
}

fn lit(text: &str) -> Result<(i64, bool), LiteralError> {
    full(text).map(|l| (l.raw, l.exact))
}

fn px(text: &str) -> Result<(i64, bool), LiteralError> {
    fixed_literal(text, Scalar::Px).map(|l| (l.raw, l.exact))
}

#[test]
fn rounds_to_the_nearest_256th_ties_away_from_zero() {
    assert_eq!(lit(".25"), ok(64, true));
    assert_eq!(lit("0.001953125"), ok(1, false));
    assert_eq!(lit("-0.001953125"), ok(-1, false));
    assert_eq!(lit("1_000.5"), Err(LiteralError::OutOfRange));
    assert_eq!(px("1_000.5"), ok(256_128, true));
}

#[test]
fn exactness_reads_every_digit() {
    // Digits past any fixed precision still make a literal inexact.
    assert_eq!(lit("0.0000000000000000000000000000000001"), ok(0, false));
    assert_eq!(lit("0.50000000000000000000000000000000000"), ok(128, true));
    // Just either side of a tie.
    assert_eq!(lit("0.0019531250000000000000000000000000001"), ok(1, false));
    assert_eq!(lit("0.0019531249999999999999999999999999999"), ok(0, false));
}

#[test]
fn the_neighbor_is_the_256th_rounding_did_not_choose() {
    let n = |text| full(text).map(|l| l.neighbor);
    assert_eq!(n("0.05"), Ok(12)); // 12.8/256 rounds to 13
    assert_eq!(n("0.3"), Ok(76)); // 76.8 to 77
    assert_eq!(n("-0.3"), Ok(-76));
    assert_eq!(n("0.001953125"), Ok(0)); // a tie, rounded away
    assert_eq!(n("0.0000000000000000000000000000000001"), Ok(1));
    assert_eq!(n("-0.0000000000000000000000000000000001"), Ok(-1));
    assert_eq!(n("0.25"), Ok(64)); // exact: the value itself
}

#[test]
fn range_is_the_types() {
    assert_eq!(lit("127.99609375"), ok(32767, true));
    assert_eq!(lit("-128"), ok(-32768, true));
    assert_eq!(lit("128"), Err(LiteralError::OutOfRange));
    assert_eq!(lit("127.999"), Err(LiteralError::OutOfRange));
    let huge = "99999999999999999999999999999999999999999";
    assert_eq!(lit(huge), Err(LiteralError::OutOfRange));
}

#[test]
fn malformed_text_and_integer_types_are_refused() {
    let bad = [
        "", ".", "-", "1.2.3", "--1", "1e3", "0x10", "_1", "1_", " 1", "1._5",
    ];
    for text in bad {
        assert_eq!(lit(text), Err(LiteralError::Malformed), "{text:?}");
    }
    assert_eq!(fixed_literal("1", Scalar::U8), Err(LiteralError::NotFixed));
}
