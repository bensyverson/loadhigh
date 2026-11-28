//! The temporaries die at a compiled routine's exits (06 ▸ LIR, Revision
//! 1938; decision fPnNpj; leaf hcT1Nr): behind
//! `Switches::temps_die_at_exits`, ldh-gb's dead-store pass (sm83/temps.rs)
//! reads a return (`ret`, `ret cc`) and a jump to a label of another
//! scripts' or routines' section (bank 1) as reading no temporary. Every
//! other way out still reads all twelve: `reti`, `jp hl`, a jump to a
//! label anywhere else (ROM0, the runtime), a call, a restart, the
//! section's end. temps_contract.rs checks the lowering keeps the promise.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ON: Switches = Switches {
    dead_temps: true,
    temps_die_at_exits: true,
    ..Switches::DEFAULT
};

const OFF: Switches = Switches {
    dead_temps: true,
    temps_die_at_exits: false,
    ..Switches::DEFAULT
};

const BANK1: &str = "ROMX, BANK[1]";

/// `body` as the first bank-1 section, `rest` after it.
fn program(body: &str, rest: &str) -> String {
    format!("\nSECTION \"a\", {BANK1}\nS0_B0:\n{body}{rest}")
}

/// How many lines the switch deletes from the program.
fn deleted(body: &str, rest: &str) -> usize {
    let code = program(body, rest);
    let off = track_with(OFF, || track_code(&code));
    let on = track_with(ON, || track_code(&code));
    assert_eq!(off, code, "the pass alone must keep every store here");
    off.lines().count() - on.lines().count()
}

/// Another scripts' and routines' section, and a ROM0 one.
const OTHERS: &str =
    "\nSECTION \"b\", ROMX, BANK[1]\nS1_B0:\n\tret\n\nSECTION \"k\", ROM0\nWalk:\n\tret\n";

#[test]
fn a_store_before_a_return_is_dead() {
    assert_eq!(deleted("\tld a, 1\n\tldh [hT0 + 2], a\n\tret\n", ""), 1);
    // Both bytes of a wide temporary, and hWide's.
    assert_eq!(
        deleted(
            "\tldh [hT0], a\n\tldh [hT0 + 1], a\n\tldh [hWide + 3], a\n\tret\n",
            ""
        ),
        3
    );
}

#[test]
fn a_store_read_before_the_return_is_kept() {
    assert_eq!(
        deleted(
            "\tldh [hT0 + 2], a\n\tld a, 0\n\tldh a, [hT0 + 2]\n\tld [$C010], a\n\tret\n",
            ""
        ),
        0
    );
}

#[test]
fn a_conditional_return_reads_none_but_its_fall_through_reads_on() {
    // Overwritten on the fall-through: dead.
    assert_eq!(
        deleted(
            "\tldh [hT0], a\n\tret z\n\tld a, 1\n\tldh [hT0], a\n\tret\n",
            ""
        ),
        2
    );
    // Read on the fall-through: kept; the second store is dead.
    assert_eq!(
        deleted(
            "\tldh [hT0], a\n\tret nc\n\tldh a, [hT0]\n\tld [$C010], a\n\tret\n",
            ""
        ),
        0
    );
}

#[test]
fn a_jump_into_another_bank_1_section_reads_none() {
    assert_eq!(deleted("\tldh [hT0 + 4], a\n\tjp S1_B0\n", OTHERS), 1);
    assert_eq!(
        deleted(
            "\tldh [hT0 + 4], a\n\tcp 1\n\tjp z, S1_B0\n\tld a, 2\n\tldh [hT0 + 4], a\n\tret\n",
            OTHERS
        ),
        2
    );
}

#[test]
fn every_other_way_out_still_reads_every_temporary() {
    for out in [
        "\treti\n",
        "\tjp hl\n",
        // A ROM0 label: a kernel of the backend's or the runtime's.
        "\tjp Walk\n",
        // A label of no section of the text: the runtime's.
        "\tjp MainLoop\n",
        // The section's end.
        "\tld a, 1\n",
    ] {
        assert_eq!(
            deleted(&format!("\tldh [hT0 + 6], a\n{out}"), OTHERS),
            0,
            "{out}"
        );
    }
    for out in [
        "\tjp c, Walk\n",
        "\tjr nz, MainLoop\n",
        "\tcall S1_B0\n",
        "\tcall z, S1_B0\n",
        "\trst $08\n",
    ] {
        assert_eq!(
            deleted(
                &format!("\tldh [hT0 + 6], a\n{out}\tld a, 1\n\tldh [hT0 + 6], a\n\tret\n"),
                OTHERS
            ),
            1,
            "only the second store dies: {out}"
        );
    }
}

#[test]
fn a_section_outside_bank_1_is_left_as_it_was() {
    let code = "\nSECTION \"k\", ROM0\nWalk:\n\tldh [hT0], a\n\tret\n";
    assert_eq!(track_with(ON, || track_code(code)), code);
}

#[test]
fn the_default_reads_none_at_a_return() {
    let code = program("\tld a, 1\n\tldh [hT0 + 2], a\n\tret\n", "");
    let out = track_code(&code);
    assert!(!out.contains("ldh [hT0 + 2]"), "{out}");
}
