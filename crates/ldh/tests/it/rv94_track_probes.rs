//! Review rv94-track probes of step 4.4 (track/ind.rs, Switches::reoffset).
//! All pass: they pin edges the review swept exhaustively with a model
//! (scratchpad rv94t_sweep.py / rv94t_join.py: every pointee low byte,
//! 1.5 M runs, 0 mismatches).

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

fn tracked(body: &str) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(Switches::DEFAULT, || track_code(&code))
}

fn flat(k: u8) -> String {
    format!("\tld hl, $CC00\n\tld a, [hl+]\n\tld h, [hl]\n\tadd {k}\n\tld l, a\n")
}

fn wide(k: u8) -> String {
    format!("{}\tjr nc, @+3\n\tinc h\n", flat(k))
}

fn two(first: &str, second: &str) -> String {
    format!("{first}\tld a, [hl]\n\tld c, a\n{second}\tld a, [hl]\n\tcp 5\n\tret\n")
}

/// The widest steps a wide pointer takes, 0 to 255 and 255 to 1, carry
/// and borrow at the page's last byte: the carry form, never `L` alone.
#[test]
fn the_widest_wide_steps_use_the_carry_form() {
    let up = tracked(&two(&wide(1), &wide(255)));
    assert!(
        up.contains("\tld a, l\n\tadd 254\n\tld l, a\n\tjr nc, @+3\n\tinc h\n"),
        "{up}"
    );
    let down = tracked(&two(&wide(255), &wide(1)));
    assert!(
        down.contains("\tld a, l\n\tsub 254\n\tld l, a\n\tjr nc, @+3\n\tdec h\n"),
        "{down}"
    );
}

/// A flat pointer stepped after a walk off its last named offset (and
/// back) never moves `L` alone from outside what the prologues named.
#[test]
fn a_flat_pointer_walked_past_its_largest_offset_steps_sixteen_bits() {
    let body = two(
        &format!("{}\tinc hl\n\tinc hl\n\tinc hl\n\tinc hl\n", flat(2)),
        &flat(200),
    );
    let on = tracked(&body);
    // Offset 6 is past the largest named so far (2) but within the one
    // the target names (200): `L` alone is what the flat promise covers.
    assert!(
        on.contains("\tld a, l\n\tadd 194\n\tld l, a\n\tld a, [hl]\n"),
        "{on}"
    );
    let back = tracked(&two(
        &format!("{}\tinc hl\n\tinc hl\n\tinc hl\n\tinc hl\n", flat(2)),
        &flat(1),
    ));
    // Target 1 is below c.k = 6, and 6 > max(reach 2, 1): sixteen bits.
    assert!(
        back.contains("\tld a, l\n\tsub 5\n\tld l, a\n\tjr nc, @+3\n\tdec h\n"),
        "{back}"
    );
}
