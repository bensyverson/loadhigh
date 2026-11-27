//! Reviewer probes of 0c1a7d68 (the tracker's region order, waiting joins
//! and local-label scope; ldh-gb track/walk.rs, sm83 blocks.rs).

use ldh_gb::track_code;

fn section(body: &str) -> String {
    format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}")
}

/// The dead cycle of `dead_blocks_do_not_weaken_the_join_they_jump_to`,
/// but a table names `D1`: it is entered from unseen, runs from nothing
/// and changes the byte, so the join must forget it.
#[test]
fn a_cycle_only_a_table_enters_still_reaches_its_join() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tjp L\nD1:\n\tld a, 9\n\tld [$C010], a\n\tld a, 3\n\tjp D2\nD2:\n\tjp z, D1\n\tjp L\nL:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n\nSECTION \"d\", ROM0\n\tdw D1\n";
    let out = track_code(&section(body));
    assert!(out.contains("L:\n\tld a, [$C010]\n"), "{out}");
}

/// A region entered only by falling from one that waits on a dead cycle is
/// dead too; one entered by falling from live code is not, though its
/// other way in is dead.
#[test]
fn a_join_with_one_live_and_one_dead_way_in_keeps_the_live_way_s_facts() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tjp M\nD1:\n\tld a, 9\n\tld [$C010], a\n\tjp z, D1\n\tjp L\nM:\n\tld b, 2\nL:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    let out = track_code(&section(body));
    assert!(out.contains("L:\n\tld [$C020], a\n"), "{out}");
}

/// A local label in the scope of a full-form local label (`Fa.y:` does
/// not open a scope in RGBDS): the jump and the label resolve alike, so
/// liveness reads the jump at the label it reaches, which stores A.
#[test]
fn a_local_label_after_a_full_form_local_resolves_with_its_jump() {
    let a1 = |k: u8| format!("\tld h, d\n\tld a, e\n\tadd {k}\n\tld l, a\n");
    let body = format!(
        "Fa:\n{}\tld [hl], b\nFa.y:\n{}\tjr .next\n\tret\n.next:\n\tld [$C020], a\n\tret\nFb:\n.next:\n\txor a\n\tld [$C021], a\n\tret\n",
        a1(2),
        a1(3)
    );
    let out = track_code(&section(&body));
    assert!(
        out.contains("\tadd 3\n\tld l, a\n\tjr .next\n")
            || out.contains("\tld a, l\n\tjr .next\n")
            || out.contains("\tadd 1\n\tld l, a\n\tjr .next\n"),
        "{out}"
    );
}
