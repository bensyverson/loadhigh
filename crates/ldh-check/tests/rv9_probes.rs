//! Review rv9 of 55ad4f1 (rulings ▸ Thirty-ninth round 3 and 4, open
//! questions 96 and 97), checker side. Each probe is ignored and fails as
//! the code stands; it asserts the behavior a fix should give, so it is the
//! fix's red test. Helpers follow thirty_ninth_round.rs.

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

const TWO: &str = "sprite lead 16x16 (rest) part hat (eighth, quarter, half)\nsprite harmony 16x16 (rest) part hat (eighth, quarter, half)\n";

/// patterns.rs `qualified_of_another_type` and `qualified_names_nothing`
/// take only two-segment paths (`let [qualifier, _] = path`), and
/// `exhaustive` counts any longer path by its last segment, so a match on
/// `lead.hat` written with `harmony.Hat.…` arms (a copy-paste between the
/// four row sprites of 05-kernel-sequencer) is clean. A declared enum's
/// `Feel.calm` against a `Mood` is D-TYPE-MISMATCH per arm and the match is
/// not exhaustive (03 ▸ Unions, Revision 19); 03 Revision 30 says a part's
/// variant is written qualified "as `Dir.up` is".
#[test]
#[ignore = "rv9 probe: fails until qualified part-variant patterns are checked"]
fn a_match_arm_of_another_sprites_part_enum_is_a_mismatch() {
    let src = format!(
        "{TWO}proc p() {{\n  match lead.hat {{\n    harmony.Hat.eighth => {{}}\n    harmony.Hat.quarter => {{}}\n    harmony.Hat.half => {{}}\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 3, "{:?}", all(&src));
    assert_eq!(
        of(&src, "D-MATCH-NOT-EXHAUSTIVE").len(),
        1,
        "{:?}",
        all(&src)
    );
}

/// As above, with two parts of one sprite whose variants share names.
#[test]
#[ignore = "rv9 probe: fails until qualified part-variant patterns are checked"]
fn a_match_arm_of_another_part_of_the_same_sprite_is_a_mismatch() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide) part trick from \"t.png\" (bare, wide)\nproc p() {\n  match lead.hat {\n    lead.Trick.bare => {}\n    lead.Trick.wide => {}\n  }\n}\n";
    assert_eq!(of(src, "D-TYPE-MISMATCH").len(), 2, "{:?}", all(src));
    assert_eq!(of(src, "D-MATCH-NOT-EXHAUSTIVE").len(), 1, "{:?}", all(src));
}

/// The same gap in an `if let` pattern (patterns.rs `bind_pattern`).
#[test]
#[ignore = "rv9 probe: fails until qualified part-variant patterns are checked"]
fn an_if_let_pattern_of_another_sprites_part_enum_is_a_mismatch() {
    let src = format!(
        "{TWO}proc p() {{\n  if let harmony.Hat.eighth = lead.hat {{\n    lead.hat = .half\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(&src));
}

/// A qualified part variant the part lacks, in a pattern: neither
/// resolved nor refused (patterns.rs `qualified_names_nothing` takes two
/// segments only), where `Mood.nosuch` and `lead.Hat.nosuch` in an
/// expression are D-UNKNOWN-NAME. Recorded by the builder as a gap.
#[test]
#[ignore = "rv9 probe: fails until qualified part-variant patterns are checked"]
fn a_match_arm_naming_a_variant_the_part_lacks_is_unknown() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide)\nproc p() {\n  match lead.hat {\n    lead.Hat.bare => {}\n    lead.Hat.wide => {}\n    lead.Hat.nosuch => {}\n  }\n}\n";
    assert_eq!(of(src, "D-UNKNOWN-NAME").len(), 1, "{:?}", all(src));
}

/// `lead.Hat = .wide`, the part's enum written where its field `lead.hat`
/// was meant: D-PART-TYPE-WRITTEN before 55ad4f1 (old parts.rs
/// `sprite_lacks`, reached from `sprite_place`), and now nothing, since
/// `sprite_lacks` returns None for every member but `pending`. The write
/// sets nothing a program can read.
#[test]
#[ignore = "rv9 probe: fails until a write to a part's enum name is refused"]
fn writing_to_a_parts_enum_name_is_refused() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide)\nproc p() {\n  lead.Hat = .wide\n}\n";
    assert!(!all(src).is_empty(), "lead.Hat = .wide checks clean");
}

/// `let x: u8 = lead.Hat`: the enum's name as a value, refused before
/// 55ad4f1 (D-PART-TYPE-WRITTEN), now Unknown and silent, as `Mood` alone
/// is (the builder's gap 4). rv7_fixes.rs pins only that the two agree.
#[test]
#[ignore = "rv9 probe: fails until an enum's name as a value is refused"]
fn a_parts_enum_named_as_a_value_is_refused() {
    let src =
        "sprite lead 16x16 (rest) part hat (bare, wide)\nproc p() {\n  let x: u8 = lead.Hat\n}\n";
    assert!(!all(src).is_empty(), "let x: u8 = lead.Hat checks clean");
}
