//! Reviewer rv94-temps's probes of the dead temporary stores (ldh-gb
//! sm83/temps.rs, leaf Ed4VPL, commit 76153b7e). The ignored tests are red
//! probes of latent gaps: text the emitter does not write today in a bank-1
//! section, where the pass would delete a store some path reads.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ON: Switches = Switches {
    dead_temps: true,
    ..Switches::DEFAULT
};

const OFF: Switches = Switches {
    dead_temps: false,
    ..Switches::DEFAULT
};

fn tracked(body: &str, sw: Switches) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(sw, || track_code(&code))
}

/// How many lines the switch deletes from `body`.
fn deleted(body: &str) -> usize {
    tracked(body, OFF).lines().count() - tracked(body, ON).lines().count()
}

/// A store to `hT0 + 1`, `mid`, then another: the first must stay, and
/// the control (`nop` for `mid`) loses it.
fn kept_across(mid: &str) {
    let with = |m: &str| format!("\tldh [hT0 + 1], a\n{m}\n\tld a, 1\n\tldh [hT0 + 1], a\n\tret\n");
    assert_eq!(
        deleted(&with(mid)),
        0,
        "{mid}:\n{}",
        tracked(&with(mid), ON)
    );
    assert!(deleted(&with("\tnop")) > 0);
}

#[test]
fn spellings_the_parser_leaves_opaque_keep_the_store() {
    for mid in [
        "\tld a, [hli]",
        "\tld a, [hld]",
        "\tld a, [$ff00+c]",
        "\tld a, [$FF00 + c]",
        "\tldh a, [hWide - 1]",
        "\tldh a, [(hT0 + 1)]",
        "\tldh a, [hT0 + $1]",
        "\tLDH A, [hT0 + 1]",
        "\tldh a, [ hT0 + 1 ]",
    ] {
        kept_across(mid);
    }
}

#[test]
fn exits_keep_the_store() {
    for mid in [
        "\tret nc",
        "\tcall c, Far",
        "\trst $38",
        "\tjp z, Other + 3",
        "\tjr nz, .elsewhere",
        "\tjp nz, @+7",
    ] {
        kept_across(mid);
    }
}

#[test]
fn a_jump_to_a_local_label_of_another_scope_keeps_the_store() {
    // `.x` is S0_B0's; the jump is under Two, whose `.x` is not here.
    let body = "\tjr .x\n.x\n\tret\nTwo:\n\tldh [hT0 + 1], a\n\tjr .x\n";
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
fn a_store_in_a_two_way_diamond_read_after_the_join_is_kept() {
    let body = "\tcp 1\n\tjr z, .b\n\tldh [hT0], a\n\tjr .j\n.b\n\tld a, 2\n\tldh [hT0], a\n.j\n\tldh a, [hT0]\n\tld [$C000], a\n\tld a, 0\n\tldh [hT0], a\n\tret\n";
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
fn a_saved_temporary_restored_after_a_call_and_read_is_kept() {
    // save_temps / restore_temps's shape (calls.rs) round an emit.
    let body = "\tldh a, [hT0]\n\tld c, a\n\tpush bc\n\tcall Emit\n\tpop bc\n\tld a, c\n\tldh [hT0], a\n\tldh a, [hT0]\n\tld [$C000], a\n\tret\n";
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
#[ignore = "rv94 red probe: a column-0 IF/ELSE reads as a label, so the ELSE branch's read is not on the first store's path"]
fn conditional_assembly_hides_a_read() {
    let body = "\tldh [hT0 + 1], a\nIF DEF(X)\n\tld a, 1\n\tldh [hT0 + 1], a\nELSE\n\tldh a, [hT0 + 1]\n\tld [$C000], a\nENDC\n\tret\n";
    // Without X the first store is read in the ELSE branch, so it stays;
    // with the text in order the pass sees store, overwrite, read: the
    // first store looks dead.
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
#[ignore = "rv94 red probe: a MACRO body in a bank-1 section reads as code that falls into what follows ENDM"]
fn macro_bodies_are_not_code_in_place() {
    let body =
        "\tret\nMACRO PUT\n\tldh [hT0 + 1], a\nENDM\nTwo:\n\tld a, 1\n\tldh [hT0 + 1], a\n\tret\n";
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
#[ignore = "rv94 red probe: REPT's later turns read the body's store; the pass reads the text once"]
fn rept_repeats_the_read() {
    let body = "REPT 2\n\tldh a, [hT0 + 1]\n\tinc a\n\tldh [hT0 + 1], a\nENDR\n\tld [$C000], a\n\tld a, 0\n\tldh [hT0 + 1], a\n\tret\n";
    assert_eq!(deleted(body), 0, "{}", tracked(body, ON));
}

#[test]
#[ignore = "rv94 red probe: a pop reads the stack, which `ld sp, hl` may point at a temporary"]
fn a_pop_with_sp_at_a_temporary_reads_it() {
    kept_across("\tld hl, hT0\n\tld sp, hl\n\tpop bc\n\tld sp, $E000");
}
