//! The elaborator's constructions, template strings, `is` and calls
//! (design part 12 ▸ The core language, Expressions; ▸ Positions), over a
//! probe; the declarations are core_elab_members.rs's.

use ldh_check::core_lang::debug::ProbeWant;

use crate::core_elab_members::{clean, refused, refused_keeping, run, settled};

#[test]
fn an_implicit_member_is_typed_by_the_expected_type() {
    assert_eq!(clean("Mood", ".mad"), "Mood.mad: Mood");
    assert_eq!(clean("Act", ".Idle"), "Act.Idle: Act");
    assert_eq!(
        clean("foe_kinds.Row", ".BAT"),
        "foe_kinds.BAT: foe_kinds.Row"
    );
    let d = refused("Mood", ".glad");
    assert!(d.starts_with("D-UNKNOWN-NAME [glad]"), "{d}");
    let d = refused("u8", ".up");
    assert!(d.contains("u8.up"), "{d}");
}

#[test]
fn an_implicit_member_with_no_expected_type_is_d_annotation_needed() {
    let p = settled(".mad");
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-ANNOTATION-NEEDED [.mad]"),
        "{:?}",
        p.diags
    );
    assert!(p.diags[0].contains("Mood.mad"), "{:?}", p.diags);
}

#[test]
fn a_tuple_is_a_vector_construction_by_the_expected_type() {
    assert_eq!(clean("v2", "(1, 2)"), "v2(1.0px, 2.0px): v2");
    assert_eq!(clean("vel2", "(0.5, f)"), "vel2(0.5fx, f): vel2");
    let d = refused("v2", "(1, ok)");
    assert!(d.starts_with("D-TYPE-MISMATCH [ok]"), "{d}");
    assert!(d.contains("component y of (1, ok)"), "{d}");
    let d = refused("u8", "(1, 2)");
    assert!(d.contains("found a tuple"), "{d}");
    let d = refused("v2", "(1, 2, 3)");
    assert!(d.contains("found a tuple"), "{d}");
    let p = settled("(1, 2)");
    assert!(
        p.diags[0].starts_with("D-ANNOTATION-NEEDED"),
        "{:?}",
        p.diags
    );
}

#[test]
fn an_array_literal_holds_each_element_to_the_element_type() {
    assert_eq!(clean("u8[2]", "[1, b]"), "[1u8, b]: u8[2]");
    let d = refused("u8[2]", "[1, ok]");
    assert!(d.contains("array element 1"), "{d}");
    let d = refused("u8[2]", "[1, 2, 3]");
    assert!(d.contains("use an array of the expected length"), "{d}");
    let p = settled("[b, b]");
    assert_eq!(p.expr, "[b, b]: u8[2]");
}

#[test]
fn an_array_rule_binds_its_name_and_holds_its_element_to_the_element_type() {
    let e = clean("u8[3]", "[for i in 0..3: i]");
    assert!(e.starts_with("[for "), "{e}");
    assert!(e.ends_with(": u8[3]"), "{e}");
    let d = refused("u8[3]", "[for i in 0..3: ok]");
    assert!(d.starts_with("D-TYPE-MISMATCH [ok]"), "{d}");
}

#[test]
fn a_template_strings_holes_are_typed_with_no_expectation() {
    assert_eq!(
        clean("text", "\"hp {b} at {v.x}\""),
        "f\"hp {b} at {v.x}\": text"
    );
    let d = refused("text", "\"hp {wk?.hp}\"");
    assert!(d.starts_with("D-OPTIONAL-RESULT"), "{d}");
    assert!(d.contains("printed"), "{d}");
}

#[test]
fn an_is_test_looks_its_variant_up_in_the_subjects_type() {
    assert_eq!(clean("bool", "act is .Move"), "(act is .Move): bool");
    assert_eq!(clean("bool", "act is Act.Hit"), "(act is .Hit): bool");
    let d = refused("bool", "act is .Run");
    assert!(d.starts_with("D-UNKNOWN-NAME [Run]"), "{d}");
    let d = refused("bool", "act is Mood.calm");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("an is test"), "{d}");
}

/// 03 defines `is` for unions only: on an enum, or `Dir`, it is refused
/// (rulings ▸ Sixty-fifth round 1), in either spelling of the variant.
#[test]
fn an_is_test_on_an_enum_is_d_type_mismatch() {
    for value in ["mood is .mad", "mood is Mood.mad", "Dir.up is .up"] {
        let d = refused("bool", value);
        assert!(d.starts_with("D-TYPE-MISMATCH ["), "{value}: {d}");
        assert!(d.contains("in an is test"), "{value}: {d}");
        assert!(d.ends_with("| compare an enum with =="), "{value}: {d}");
    }
    let d = refused("bool", "mood is .mad");
    assert!(d.contains("found Mood (mood)"), "{d}");
}

#[test]
fn a_union_variant_with_a_payload_holds_each_field_to_its_type() {
    assert_eq!(clean("Act", ".Move(by: s)"), "Act.Move(by: s): Act");
    assert_eq!(
        clean("Act", "Act.Hit(3, true)"),
        "Act.Hit(dmg: 3u8, crit: true): Act"
    );
    // The variant keeps its type beside its refused payload (rv77a F2).
    let d = refused_keeping("Act", ".Move(by: 200)");
    assert!(d.starts_with("D-LITERAL-RANGE [200]"), "{d}");
    assert!(d.contains("argument by of Act.Move"), "{d}");
}

#[test]
fn a_record_construction_holds_each_field_to_its_type() {
    assert_eq!(
        clean("Foe", "Foe(hp: 1, atk: b)"),
        "Foe { hp: 1u8, atk: b }: Foe"
    );
    // The record keeps its type beside its refused field (rv77a F2).
    let d = refused_keeping("Foe", "Foe(hp: 1, atk: w)");
    assert!(d.starts_with("D-NARROWING"), "{d}");
}

#[test]
fn a_generic_builtin_passes_its_want_to_a_literal_argument() {
    // `abs(300)` is typed as `300` would be: a u16 here, folded exactly.
    assert_eq!(clean("u16", "abs(300)"), "300u16: u16");
    assert_eq!(clean("i8", "abs(-5)"), "5i8: i8");
    let d = refused("u8", "abs(-300)");
    assert!(d.starts_with("D-LITERAL-RANGE"), "{d}");
    assert_eq!(clean("i8", "abs(s)"), "abs(s): i8");
    assert_eq!(clean("u8", "min(b, 3)"), "min(b, 3u8): u8");
    assert_eq!(clean("u8", "max(2, 7)"), "7u8: u8");
    // Two numbers of two types meet as `+`'s operands do: D-MIXED-TYPES
    // (its remedy is worded for an operator, not a call: reported).
    let d = refused("u16", "max(w, b)");
    assert!(d.starts_with("D-MIXED-TYPES"), "{d}");
    assert_eq!(clean("i8", "sign(f)"), "sign(f): i8");
    let p = run("var probe: u8 = min(b, s)", ProbeWant::Declared);
    assert!(p.diags[0].starts_with("D-MIXED-TYPES"), "{:?}", p.diags);
}

#[test]
fn rand_of_two_literals_takes_the_expected_integer_type() {
    assert_eq!(clean("u16", "rand(1, 300)"), "rand(1u16, 300u16): u16");
    let d = refused("u8", "rand(1, 300)");
    assert!(d.starts_with("D-LITERAL-RANGE [300]"), "{d}");
    assert_eq!(clean("u8", "rand(b, 6)"), "rand(b, 6u8): u8");
    let p = settled("rand(1, 6)");
    assert!(
        p.diags[0].starts_with("D-ANNOTATION-NEEDED"),
        "{:?}",
        p.diags
    );
}

#[test]
fn a_builtin_with_a_fixed_signature_binds_its_arguments_as_a_callable() {
    assert_eq!(clean("u8", "angle_of(vel)"), "angle_of(vel): u8");
    // The call keeps its declared result beside its refused argument
    // (rv77a F2).
    let d = refused_keeping("vel2", "rotated(vel, 300)");
    assert!(d.starts_with("D-LITERAL-RANGE [300]"), "{d}");
    assert!(d.contains("argument by of rotated"), "{d}");
}
