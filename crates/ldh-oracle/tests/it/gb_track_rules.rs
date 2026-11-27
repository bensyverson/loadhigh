//! The register tracker's rules one by one (ldh-gb track.rs and flow.rs;
//! patterns.md Errata 71, leaf 6VaFD7), on hand-written code in the
//! scripts' bank: what it may rewrite, and each thing that must make it
//! forget or keep a prologue. The ROM-side probes are gb_track.rs; these
//! reach rules no generated program reached when each was disabled in
//! turn.

/// `body` as a script section, tracked, from its first line on.
fn tracked(body: &str) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    let out = ldh_gb::track_code(&code);
    out[out.find("S0_B0:\n").expect("the label") + 7..].to_owned()
}

const A1_3: &str = "\tld h, d\n\tld a, e\n\tadd 3\n\tld l, a\n";
const A1_4: &str = "\tld h, d\n\tld a, e\n\tadd 4\n\tld l, a\n";

fn prologues(code: &str) -> usize {
    code.matches("\tld h, d\n").count()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_next_field_is_one_inc_l_away() {
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld a, [hl]\n\tcp 5\n\tret\n"
    ));
    assert_eq!(prologues(&out), 1, "{out}");
    assert!(out.contains("\tld b, a\n\tinc l\n\tld a, [hl]\n"), "{out}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_prologue_whose_carry_is_read_stays() {
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld a, [hl]\n\tjr c, S0_B1\nS0_B1:\n\tret\n"
    ));
    assert_eq!(prologues(&out), 2, "{out}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_prologue_whose_a_is_read_sets_a() {
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld [$C000], a\n\txor a\n\tret\n"
    ));
    assert_eq!(prologues(&out), 1, "{out}");
    assert!(
        out.contains("\tinc l\n\tld a, l\n\tld [$C000], a\n"),
        "{out}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flags_and_a_are_dead_where_a_block_begins_and_live_at_other_labels() {
    let block = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld [hl], b\nS0_B1:\n\tret\n"
    ));
    assert_eq!(prologues(&block), 1, "{block}");
    let local = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld [hl], b\nL_9:\n\tret\n"
    ));
    assert_eq!(prologues(&local), 2, "{local}");
}

/// A table naming `S0_B1`, so a jump may arrive there from anywhere.
const TABLE: &str = "\nSECTION \"d\", ROM0\n\tdw S0_B1\n";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_label_and_a_call_forget_the_registers() {
    // A label a table names (since leaf Im7MIu's meet, one reached only
    // from the line before keeps what that line knew: gb_track_meet.rs).
    for between in ["S0_B1:\n", "\tcall Elsewhere\n"] {
        let out = tracked(&format!(
            "{A1_3}\tld a, [hl]\n{between}{A1_4}\tld a, [hl]\n\tcp 5\n\tret\n{TABLE}"
        ));
        assert_eq!(prologues(&out), 2, "{between}: {out}");
    }
}

#[test]
fn a_known_byte_is_not_loaded_or_stored_again() {
    let out = tracked(
        "\tld a, [$C100]\n\tld b, a\n\tld [$C101], a\n\tld a, 7\n\tld a, [$C100]\n\tld [$C101], a\n\tret\n",
    );
    assert_eq!(
        out,
        "\tld a, [$C100]\n\tld b, a\n\tld [$C101], a\n\tld a, 7\n\tld a, b\n\tret\n"
    );
}

/// After a store that may share its byte, the byte is loaded again
/// rather than taken from `B`, which holds its old value.
fn reloaded(store: &str, place: &str) -> bool {
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld a, [$C100]\n\tld b, a\n{store}\tld a, {place}\n\tret\n"
    ));
    out.contains(&format!("{store}\tld a, {place}\n"))
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_store_forgets_absolute_bytes_and_back() {
    assert!(reloaded("\tld [hl], c\n", "[$C100]"));
    // A record byte remembered, then an absolute store.
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n\tld [$C200], a\n\tld a, [hl]\n\tld [$C100], a\n\txor a\n\tld a, [hl]\n\tret\n"
    ));
    assert!(
        out.ends_with("\tld [$C100], a\n\txor a\n\tld a, [hl]\n\tret\n"),
        "{out}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_store_through_an_unknown_pointer_forgets_everything() {
    assert!(reloaded("\tld [bc], a\n", "[$C100]"));
    assert!(reloaded("\tldh [rP1], a\n", "[$C100]"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_store_at_an_unrelated_low_byte_forgets_the_record() {
    let out = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n\tld l, c\n\tld [hl], c\n{A1_3}\tld a, [hl]\n\tcp 1\n\tret\n"
    ));
    assert!(
        out.ends_with("\tld l, a\n\tld a, [hl]\n\tcp 1\n\tret\n"),
        "{out}"
    );
    // At another offset from the same `E`, the remembered byte stands:
    // `A` still holds it, since the prologues between left `A` alone.
    let kept = tracked(&format!(
        "{A1_3}\tld a, [hl]\n\tld b, a\n{A1_4}\tld [hl], c\n{A1_3}\tld a, [hl]\n\tcp 1\n\tret\n"
    ));
    assert!(
        kept.ends_with("\tinc l\n\tld [hl], c\n\tdec l\n\tcp 1\n\tret\n"),
        "{kept}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_sections_outside_the_scripts_bank_are_left_alone() {
    let code =
        format!("\nSECTION \"w\", ROM0\nX:\n{A1_3}\tld a, [hl]\n{A1_4}\tld a, [hl]\n\tcp 5\n");
    assert_eq!(ldh_gb::track_code(&code), code);
}
