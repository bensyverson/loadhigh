//! Leaf gXo9PK (2) and (3): a part's diagnostics give remedies a program
//! can follow; a plain enum's keep theirs. Since rulings ▸ Thirty-ninth
//! round 4 a part's D-TYPE-MISMATCH remedy is an enum's.

use ldh_diag::Diagnostic;

const SRC: &str = "sprite drums 16x16 (rest) part who (kick, snare)\nenum Look { bare, wide }\nvar l: Look = .bare\nproc p() {\n";

fn checked(body: &str) -> Vec<Diagnostic> {
    let src = format!("{SRC}{body}}}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// The remedy of the one diagnostic of `code`.
fn remedy(body: &str, code: &str) -> String {
    let ds = checked(body);
    let hits: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(hits.len(), 1, "{ds:?}");
    hits[0].remedy.clone().unwrap_or_default()
}

#[test]
fn a_number_set_to_a_part_is_offered_the_conversion() {
    // The part's own remedy (assign a variant, or match) existed because
    // `as` could not reach a part's enum; rulings ▸ Thirty-ninth round 4
    // (open question 97, option b) made `n as drums.Who` legal, so a part
    // gets an enum's remedy.
    let r = remedy("  drums.who = 3\n", "D-TYPE-MISMATCH");
    // The remedy prints the `as` (diagnostics audit ▸ Part 1, leaf `KBAUT9`).
    assert_eq!(r, "write 3 as drums.Who, or change the declaration");
}

#[test]
fn a_number_set_to_a_part_has_no_fix() {
    let ds = checked("  drums.who = true\n");
    assert!(ds.iter().all(|d| d.fixes.is_empty()), "{ds:?}");
}

#[test]
fn a_number_set_to_an_enum_keeps_the_conversion_remedy() {
    let r = remedy("  l = 3\n", "D-TYPE-MISMATCH");
    assert_eq!(r, "write 3 as Look, or change the declaration");
}

#[test]
fn an_unknown_variant_of_a_part_points_at_the_part_list() {
    let r = remedy("  drums.who = .tall\n", "D-UNKNOWN-NAME");
    assert!(!r.contains("declare it"), "{r}");
    assert!(r.contains("kick, snare"), "{r}");
    assert!(r.contains("part who of sprite drums"), "{r}");
}

#[test]
fn an_unknown_member_of_an_enum_keeps_its_remedy() {
    let r = remedy("  l = .tall\n", "D-UNKNOWN-NAME");
    assert_eq!(r, "declare it, or fix the spelling");
}
