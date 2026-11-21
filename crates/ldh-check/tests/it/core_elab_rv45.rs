//! Leaf 7i6aAO's fixes of review rv45 in the elaborator's `operands`
//! judge, past the reviewer's probes (rv45_probes.rs): an `if` of literals
//! folded value by value at depth and length, constant shift counts of a
//! typed `let`, a shifted literal's type from its place, `min`/`max`'s
//! remedy as a call, and wordings today's checker gives.

use ldh_check::core_lang::debug::{Probe, ProbeWant};

use super::core_elab::run;

const MORE: &str = "var d: Dir = .up\nlet SH: u8 = 8\nlet SN: i8 = -1\nlet S3: i8 = 3\n";

fn into(ty: &str, value: &str) -> Probe {
    run(
        &format!("{MORE}var probe: {ty} = {value}"),
        ProbeWant::Declared,
    )
}

fn clean(ty: &str, value: &str) -> String {
    let p = into(ty, value);
    assert!(p.diags.is_empty(), "{ty} = {value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{ty} = {value}: {:?}", p.defects);
    p.expr
}

fn refused(ty: &str, value: &str) -> String {
    let p = into(ty, value);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, "<unknown>", "{ty} = {value}");
    assert_eq!(p.diags.len(), 1, "{ty} = {value}: {:?}", p.diags);
    p.diags[0].clone()
}

#[test]
fn an_if_of_literals_folds_with_a_literal_value_by_value() {
    assert_eq!(
        clean("u16", "1 + (if ok { 1 } else { 300 })"),
        "(if ok then 2u16 else 301u16): u16"
    );
    // Exact, as two literals are: 400 is never computed in a `u8`.
    assert_eq!(
        clean("u8", "(if ok { 200 } else { 150 }) * 2 - 300"),
        "(if ok then 100u8 else 0u8): u8"
    );
    assert_eq!(
        clean("bool", "1 < (if ok { 1 } else { 300 })"),
        "(if ok then false else true): bool"
    );
    assert_eq!(
        clean("i8", "-(if ok { 1 } else { -2 })"),
        "(if ok then -1i8 else 2i8): i8"
    );
    assert_eq!(
        clean("u16", "(if ok { 1 } else { 2 }) << SH"),
        "(if ok then 256u16 else 512u16): u16"
    );
    assert_eq!(
        refused("i8", "-(if ok { 1 } else { -128 })"),
        "D-LITERAL-RANGE [-(if ok { 1 } else { -128 })] -(if ok { 1 } else { -128 }) does not fit i8 (max 127) in probe | use i16 for probe, or write a value up to 127"
    );
}

#[test]
fn literal_ifs_at_depth_and_length_cost_no_defect() {
    let n = 120;
    let deep = format!("{}1{}", "if ok { 1 } else { ".repeat(n), " }".repeat(n));
    for (ty, value) in [
        ("u16", format!("1 + ({deep})")),
        ("i16", format!("-({deep})")),
        ("u16", format!("({deep}) << 2")),
    ] {
        let p = into(ty, &value);
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        assert!(
            p.diags.iter().all(|d| d.starts_with("D-NESTING-TOO-DEEP")),
            "{:?}",
            p.diags
        );
    }
    let long = format!("(if ok {{ 1 }} else {{ 2 }}){}", " + 1".repeat(1000));
    assert_eq!(
        clean("u16", &long),
        "(if ok then 1001u16 else 1002u16): u16"
    );
    // Five `if`s of four values each: past the pairs a fold makes, each
    // takes its default and the sums meet as typed values do.
    let four = "(if ok { 1 } else if ok { 2 } else if ok { 3 } else { 4 })";
    let many = [four; 5].join(" + ");
    let p = into("u8", &many);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{:?}", p.diags);
}

#[test]
fn a_typed_constant_count_is_judged_by_its_value() {
    assert_eq!(
        refused("u8", "b << SH"),
        "D-LITERAL-RANGE [SH] SH does not fit a shift count of u8 (max 7) in b << SH | use a count from 0 to 7: a shift by 8 or more leaves no bits of a u8"
    );
    // A negative one of a signed type is reported once, as its value.
    assert_eq!(
        refused("u8", "b << SN"),
        "D-LITERAL-RANGE [SN] SN does not fit a shift count of u8 (max 7) in b << SN | use a count from 0 to 7: a shift by 8 or more leaves no bits of a u8"
    );
    assert_eq!(clean("u8", "b << S3"), "(b << 3u8 : u8 by u8): u8");
    assert_eq!(clean("u16", "1 << SH"), "256u16: u16");
    assert_eq!(clean("u16", "1 << (0 +| 9)"), "512u16: u16");
    assert_eq!(
        refused("u8", "1 << SN"),
        "D-LITERAL-RANGE [SN] SN does not fit a shift count in 1 << SN | use a count of 0 or more"
    );
}

#[test]
fn a_shifted_literal_names_its_places_type() {
    assert_eq!(
        refused("i8", "1 << b"),
        "D-ANNOTATION-NEEDED [1] the type of 1 is not known here: 1 << b shifts it by a count that is not a constant | write the literal's type: (1 as i8) << b; bits shifted past that type's width are dropped"
    );
    assert_eq!(
        refused("u8", "~0 >> b"),
        "D-ANNOTATION-NEEDED [~0] the type of ~0 is not known here: ~0 >> b shifts it by a count that is not a constant | write the literal's type: (~0 as u8) >> b; bits shifted past that type's width are dropped"
    );
    // A place that does not hold it: the smallest type that does.
    assert_eq!(
        refused("u8", "300 << b"),
        "D-ANNOTATION-NEEDED [300] the type of 300 is not known here: 300 << b shifts it by a count that is not a constant | write the literal's type: (300 as u16) << b; bits shifted past that type's width are dropped"
    );
}

#[test]
fn wordings_as_todays_checker() {
    assert_eq!(
        refused("u16", "max(b, w)"),
        "D-MIXED-TYPES [max(b, w)] max(b, w) mixes u8 b with u16 w; two numbers that meet are one type | write max((b as u16), w) fix: max((b as u16), w)"
    );
    assert_eq!(
        refused("u8", "b << mood"),
        "D-TYPE-MISMATCH [mood] expected an unsigned integer in count of <<, found Mood (mood) | write an unsigned integer count"
    );
    assert_eq!(
        refused("bool", "row < 1"),
        "D-TYPE-MISMATCH [1] expected foe_kinds.Row in a comparison with row, found 1 (1) | compare the number: row as u8 < 1"
    );
    assert_eq!(
        refused("bool", "row == -1"),
        "D-TYPE-MISMATCH [-1] expected foe_kinds.Row in a comparison with row, found -1 (-1) | a row's number is never negative: compare a row name, such as row == foe_kinds.SLIME"
    );
    assert_eq!(
        refused("bool", "p < 40000.0"),
        "D-LITERAL-RANGE [40000.0] 40000.0 does not fit px (max 32,767.996) in a comparison with p | use a value px holds"
    );
    assert_eq!(
        refused("u8", "(300)"),
        "D-LITERAL-RANGE [(300)] (300) does not fit u8 (max 255) in probe | use u16 for probe, or write a value up to 255"
    );
    assert_eq!(
        refused("u8", "(if ok { 1 } else { 2.5 }) << 1"),
        "D-ANNOTATION-NEEDED [(if ok { 1 } else { 2.5 })] the type of (if ok { 1 } else { 2.5 }) is not known here: (if ok { 1 } else { 2.5 }) << 1 shifts a fixed-point literal, whose raw bits depend on its type | write the literal's type: ((if ok { 1 } else { 2.5 }) as fx) << 1; bits shifted past that type's width are dropped"
    );
}

#[test]
fn an_ifs_values_meet_by_the_one_type_rule() {
    assert_eq!(
        clean("u8", "(if ok { ix } else { b }) + 1"),
        "((if ok then index_int<u8>(ix) else b) + 1u8 : u8): u8"
    );
    assert_eq!(
        clean("v2", "if ok { vel } else { v }"),
        "(if ok then vel2_v2<v2>(vel) else v): v2"
    );
}
