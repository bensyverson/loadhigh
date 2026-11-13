//! The cases around review rv9's probes (rv9_probes.rs) that the probes do
//! not cover: a part's variant qualified in a pattern, and a part's enum
//! named as a place or a value. Each refusal has its clean twin, since
//! Unknown absorbs what the checker does not read.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<String> {
    checked(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.message.clone())
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const LEAD: &str = "sprite lead 16x16 (rest) part hat (bare, wide)\n";
const TWO: &str = "sprite lead 16x16 (rest) part hat (eighth, quarter, half)\nsprite harmony 16x16 (rest) part hat (eighth, quarter, half)\n";

// ---- F2: a part's variant qualified in a pattern ---------------------------

#[test]
fn a_match_on_a_part_with_its_own_qualified_variants_is_clean() {
    clean(&format!(
        "{LEAD}proc p() {{\n  match lead.hat {{\n    lead.Hat.bare => {{}}\n    lead.Hat.wide => {{}}\n  }}\n}}\n"
    ));
}

#[test]
fn a_match_on_a_part_missing_one_of_its_own_qualified_variants_is_not_exhaustive() {
    let src =
        format!("{LEAD}proc p() {{\n  match lead.hat {{\n    lead.Hat.bare => {{}}\n  }}\n}}\n");
    assert_eq!(
        of(&src, "D-MATCH-NOT-EXHAUSTIVE"),
        vec!["match on lead.Hat misses wide"],
        "{:?}",
        all(&src)
    );
}

#[test]
fn a_match_mixing_another_sprites_arm_counts_only_the_scrutinees_own() {
    let src = format!(
        "{TWO}proc p() {{\n  match lead.hat {{\n    lead.Hat.eighth => {{}}\n    harmony.Hat.quarter => {{}}\n    lead.Hat.half => {{}}\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(&src));
    assert_eq!(
        of(&src, "D-MATCH-NOT-EXHAUSTIVE"),
        vec!["match on lead.Hat misses quarter"],
        "{:?}",
        all(&src)
    );
}

#[test]
fn an_if_let_with_the_parts_own_qualified_variant_is_clean() {
    clean(&format!(
        "{TWO}proc p() {{\n  if let lead.Hat.eighth = lead.hat {{\n    lead.hat = .half\n  }}\n}}\n"
    ));
}

#[test]
fn a_let_else_pattern_of_another_sprites_part_enum_is_a_mismatch() {
    let src = format!(
        "{TWO}proc p() {{\n  let harmony.Hat.eighth = lead.hat else {{\n    return\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(&src));
}

#[test]
fn a_let_else_pattern_of_the_parts_own_enum_is_clean() {
    clean(&format!(
        "{TWO}proc p() {{\n  let lead.Hat.eighth = lead.hat else {{\n    return\n  }}\n}}\n"
    ));
}

#[test]
fn a_part_variant_arm_against_a_declared_enum_is_a_mismatch() {
    let src = format!(
        "{LEAD}enum Mood {{ calm, wild }}\nproc p(m: Mood) {{\n  match m {{\n    lead.Hat.bare => {{}}\n    _ => {{}}\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(&src));
}

#[test]
fn a_declared_enum_arm_against_a_part_is_a_mismatch() {
    let src = format!(
        "{LEAD}enum Mood {{ calm, wild }}\nproc p() {{\n  match lead.hat {{\n    Mood.calm => {{}}\n    _ => {{}}\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(&src));
}

#[test]
fn a_variant_the_part_lacks_in_an_if_let_is_unknown_and_suggests_its_variants() {
    let src = format!("{LEAD}proc p() {{\n  if let lead.Hat.wid = lead.hat {{\n  }}\n}}\n");
    assert_eq!(
        of(&src, "D-UNKNOWN-NAME"),
        vec!["lead.Hat.wid is not declared; nearest: lead.Hat.wide"],
        "{:?}",
        all(&src)
    );
}

/// A frame named like the part's enum wins in a value position (04 §7 ▸
/// Sprite parts, Revision 29), but a pattern reads no frame, so the arm is
/// still the enum's variant.
#[test]
fn a_frame_named_like_the_enum_leaves_a_pattern_the_enums_variant() {
    clean(
        "sprite lead 16x16 (rest, Hat) part hat (bare, wide)\nproc p() {\n  match lead.hat {\n    lead.Hat.bare => {}\n    lead.Hat.wide => {}\n  }\n}\n",
    );
    let src = "sprite lead 16x16 (rest, Hat) part hat (bare, wide)\nproc p() {\n  match lead.hat {\n    lead.Hat.bare => {}\n    lead.Hat.nosuch => {}\n  }\n}\n";
    assert_eq!(of(src, "D-UNKNOWN-NAME").len(), 1, "{:?}", all(src));
}

#[test]
fn a_sprite_qualifier_naming_no_parts_enum_is_unknown_once() {
    let src = format!(
        "{LEAD}proc p() {{\n  match lead.hat {{\n    lead.Cap.bare => {{}}\n    _ => {{}}\n  }}\n}}\n"
    );
    assert_eq!(
        of(&src, "D-UNKNOWN-NAME"),
        vec!["lead.Cap is not declared"],
        "{:?}",
        all(&src)
    );
    assert!(
        of(&src, "D-MATCH-NOT-EXHAUSTIVE").is_empty(),
        "{:?}",
        all(&src)
    );
}

// ---- F3: a part's enum named as a place or a value -------------------------
//
// These were D-UNKNOWN-NAME, `lead.Hat is not declared; nearest: lead.hat`,
// until rulings ▸ Forty-second round 1 (question 126) moved a part's enum
// named alone to D-TYPE-AS-VALUE: "not declared" was false for it.

const LEAD_ENUM_REMEDY: &str = "write the part, lead.hat, or one of its variants, lead.Hat.bare";

fn type_as_value(src: &str) -> Vec<(String, String)> {
    checked(src)
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-AS-VALUE")
        .map(|d| (d.message.clone(), d.remedy.clone().unwrap_or_default()))
        .collect()
}

#[test]
fn writing_a_parts_enum_name_is_type_as_value_and_suggests_the_part() {
    let src = format!("{LEAD}proc p() {{\n  lead.Hat = .wide\n}}\n");
    assert_eq!(
        type_as_value(&src),
        vec![(
            "lead.Hat is the enum of part hat, a type, not a value".to_owned(),
            LEAD_ENUM_REMEDY.to_owned()
        )],
        "{:?}",
        all(&src)
    );
    assert!(of(&src, "D-UNKNOWN-NAME").is_empty(), "{:?}", all(&src));
}

#[test]
fn reading_a_parts_enum_name_as_a_value_is_type_as_value_and_suggests_the_part() {
    let src = format!("{LEAD}proc p() {{\n  let x: u8 = lead.Hat\n}}\n");
    assert_eq!(
        type_as_value(&src),
        vec![(
            "lead.Hat is the enum of part hat, a type, not a value".to_owned(),
            LEAD_ENUM_REMEDY.to_owned()
        )],
        "{:?}",
        all(&src)
    );
    assert!(of(&src, "D-UNKNOWN-NAME").is_empty(), "{:?}", all(&src));
}

/// A part's enum is an enum, so it is compared with `==`; `lead.hat is
/// .bare` was clean here until rulings ▸ Sixty-fifth round 1 refused `is`
/// on an enum (03 defines it for unions only), which the elaborator builds
/// and today's checker accepts until the cut-over.
#[test]
fn writing_and_reading_the_parts_field_and_variants_are_clean() {
    clean(&format!(
        "{LEAD}proc p() {{\n  lead.hat = .wide\n  lead.hat = lead.Hat.bare\n  let h: lead.Hat = lead.hat\n  let k = lead.Hat.wide\n  let n = 1 as lead.Hat\n  if lead.hat == .bare {{\n    lead.hat = k\n  }}\n}}\n"
    ));
    let is_test =
        format!("{LEAD}proc p() {{\n  if lead.hat is .bare {{\n    lead.hat = .wide\n  }}\n}}\n");
    let refused = all(&is_test)
        .iter()
        .any(|d| d.starts_with("D-TYPE-MISMATCH"));
    assert_eq!(
        refused,
        super::shadow::until_cut_over(false, true),
        "{:?}",
        all(&is_test)
    );
}

#[test]
fn a_frame_named_like_the_parts_enum_is_a_frame_in_a_place_and_a_value() {
    clean(
        "sprite lead 16x16 (rest, Hat) part hat (bare, wide)\nactor Singer 16x16 sprite lead {\n  frame = lead.Hat\n  wait 1\n}\nscene Main {\n  spawn Singer\n  wait 1\n}\n",
    );
}
