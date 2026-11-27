//! The register tracker's rules for a field read through a pointer
//! (ldh-gb track/ind.rs; leaf nWdjSb): `rarg`'s five-line prologue
//! (`ld hl, PTR` / `ld a, [hl+]` / `ld h, [hl]` / `add k` / `ld l, a`) that
//! follows another for the same pointer, with `HL` and the pointer's cell
//! untouched between, is `HL` stepped by the difference of the two
//! offsets. Hand-written code in the scripts' bank, as gb_track_rules.rs;
//! gb_track.rs's `pointer_reads_agree_with_the_interpreter` is the ROM
//! side.

/// `body` as a script section, tracked, from its first line on.
fn tracked(body: &str) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    let out = ldh_gb::track_code(&code);
    out[out.find("S0_B0:\n").expect("the label") + 7..].to_owned()
}

/// A prologue for the pointer at `$CC00`, offset `k`, on a record that
/// cannot cross a page.
fn flat(k: u8) -> String {
    format!("\tld hl, $CC00\n\tld a, [hl+]\n\tld h, [hl]\n\tadd {k}\n\tld l, a\n")
}

/// The same for a pointee that may cross a page.
fn wide(k: u8) -> String {
    format!("{}\tjr nc, @+3\n\tinc h\n", flat(k))
}

fn prologues(code: &str) -> usize {
    code.matches("\tld hl, $CC00\n").count()
}

#[test]
fn the_next_field_through_a_pointer_is_one_inc_l_away() {
    let out = tracked(&format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&out), 1, "{out}");
    assert!(out.contains("\tld c, a\n\tinc l\n\tld a, [hl]\n"), "{out}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pointee_that_may_cross_a_page_steps_by_inc_hl() {
    let out = tracked(&format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        wide(4),
        wide(6)
    ));
    assert_eq!(prologues(&out), 1, "{out}");
    assert!(
        out.contains("\tld c, a\n\tinc hl\n\tinc hl\n\tld a, [hl]\n"),
        "{out}"
    );
    // Farther, the step adds with its carry (Switches::reoffset, step 4.4;
    // before it, past three `inc hl`s the prologue stayed).
    let far = tracked(&format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        wide(4),
        wide(40)
    ));
    assert_eq!(prologues(&far), 1, "{far}");
    assert!(
        far.contains("\tld c, a\n\tld a, l\n\tadd 36\n\tld l, a\n\tjr nc, @+3\n\tinc h\n"),
        "{far}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_same_field_again_needs_no_prologue_and_a_backward_step_is_dec_l() {
    let same = tracked(&format!(
        "{}\tld [hl], c\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(4)
    ));
    assert_eq!(prologues(&same), 1, "{same}");
    assert!(same.contains("\tld [hl], c\n\tld a, [hl]\n"), "{same}");
    let back = tracked(&format!(
        "{}\tld [hl], c\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(5),
        flat(4)
    ));
    assert!(
        back.contains("\tld [hl], c\n\tdec l\n\tld a, [hl]\n"),
        "{back}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_far_field_adds_to_l() {
    let out = tracked(&format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(24)
    ));
    assert_eq!(prologues(&out), 1, "{out}");
    assert!(
        out.contains("\tld c, a\n\tld a, l\n\tadd 20\n\tld l, a\n\tld a, [hl]\n"),
        "{out}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_prologue_whose_carry_is_read_or_a_is_live_keeps_its_meaning() {
    // The carry its `add` sets is read: the prologue stays.
    let carry = tracked(&format!(
        "{}\tld c, a\n{}\tjr c, S0_B1\nS0_B1:\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&carry), 2, "{carry}");
    // A is read (it holds L, as the prologue leaves it): set from L.
    let live = tracked(&format!(
        "{}\tld c, a\n{}\tld [$C000], a\n\txor a\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&live), 1, "{live}");
    assert!(
        live.contains("\tinc l\n\tld a, l\n\tld [$C000], a\n"),
        "{live}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_what_changes_hl_or_the_pointer_makes_the_prologue_stay() {
    let ptr = tracked(&format!(
        "{}\tld c, a\n\tld [$CC01], a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&ptr), 2, "cell stored to: {ptr}");
    let low = tracked(&format!(
        "{}\tld c, a\n\tld [$CC00], a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&low), 2, "cell stored to: {low}");
    // `inc hl` here was a change until leaf g1BPEM followed `HL` through
    // it (ldh's tests/it/track_loops.rs); `inc h` still is.
    for between in ["\tinc h\n", "\tld hl, $C000\n", "\tld l, b\n", "\tpop hl\n"] {
        let out = tracked(&format!(
            "{}\tld c, a\n{between}{}\tld a, [hl]\n\tcp 5\n\tret\n",
            flat(4),
            flat(5)
        ));
        assert_eq!(prologues(&out), 2, "{between}: {out}");
    }
    // A label a table names (since leaf Im7MIu's meet, one reached only
    // from the line before keeps what that line knew: gb_track_meet.rs).
    for between in ["S0_B1:\n", "\tcall Elsewhere\n"] {
        let out = tracked(&format!(
            "{}\tld c, a\n{between}{}\tld a, [hl]\n\tcp 5\n\tret\n\nSECTION \"d\", ROM0\n\tdw S0_B1\n",
            flat(4),
            flat(5)
        ));
        assert_eq!(prologues(&out), 2, "{between}: {out}");
    }
    // Another pointer's prologue is its own.
    let other = tracked(&format!(
        "{}\tld c, a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5).replace("$CC00", "$CC10")
    ));
    assert_eq!(prologues(&other), 1, "{other}");
    assert!(other.contains("$CC10"), "{other}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_store_through_the_pointee_leaves_the_pointer_known() {
    let out = tracked(&format!(
        "{}\tld [hl], c\n\tld a, 0\n\tld c, a\n{}\tld [hl], c\n\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5)
    ));
    assert_eq!(prologues(&out), 1, "{out}");
}
