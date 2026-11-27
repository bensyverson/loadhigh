//! Step 4.4 (leaf AqY3Dd; ldh-gb track/ind.rs): a pointer prologue whose
//! pointer `HL` already holds at another offset steps `HL` there by any
//! distance, with `Switches::reoffset`. `L` alone moves where the pointee
//! stays on one page (the flat form's promise, which covers offsets 0 to
//! the largest a flat prologue named); otherwise the step is sixteen bits,
//! carry and all. A join keeps the pointer where every way in holds it at
//! one offset. Each test also runs with the switch off.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ON: Switches = Switches::DEFAULT;
const OFF: Switches = Switches {
    reoffset: false,
    ..Switches::DEFAULT
};

fn tracked(body: &str, sw: Switches) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(sw, || track_code(&code))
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

/// The prologue for offset 0, whose form says nothing.
fn bare() -> String {
    "\tld hl, $CC00\n\tld a, [hl+]\n\tld h, [hl]\n\tld l, a\n".to_owned()
}

fn prologues(code: &str) -> usize {
    code.matches("\tld hl, $CC00\n").count()
}

/// Two fields in a row, `between` after the first's read; A and the flags
/// are dead after the second prologue.
fn pair(first: &str, between: &str, second: &str) -> String {
    format!("{first}\tld a, [hl]\n\tld c, a\n{between}{second}\tld a, [hl]\n\tcp 5\n\tret\n")
}

#[test]
fn a_far_field_of_a_record_that_may_cross_a_page_adds_with_its_carry() {
    let body = pair(&wide(4), "", &wide(40));
    let on = tracked(&body, ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains(
            "\tld c, a\n\tld a, l\n\tadd 36\n\tld l, a\n\tjr nc, @+3\n\tinc h\n\tld a, [hl]\n"
        ),
        "{on}"
    );
    assert_eq!(prologues(&tracked(&body, OFF)), 2);
    // A near one is still whole `inc hl`s.
    let near = tracked(&pair(&wide(4), "", &wide(6)), ON);
    assert!(
        near.contains("\tld c, a\n\tinc hl\n\tinc hl\n\tld a, [hl]\n"),
        "{near}"
    );
    // The carry form is a byte longer than the bare prologue for offset
    // 0, and saves one M: the bare prologue stays.
    let to_zero = tracked(&pair(&wide(8), "", &bare()), ON);
    assert_eq!(prologues(&to_zero), 2, "{to_zero}");
}

#[test]
fn a_far_step_back_subtracts_with_its_borrow() {
    let body = pair(&wide(40), "", &wide(4));
    let on = tracked(&body, ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains(
            "\tld c, a\n\tld a, l\n\tsub 36\n\tld l, a\n\tjr nc, @+3\n\tdec h\n\tld a, [hl]\n"
        ),
        "{on}"
    );
    assert_eq!(prologues(&tracked(&body, OFF)), 2);
}

/// After `inc hl` within what a flat prologue promised, `L` alone moves.
#[test]
fn hl_moved_within_the_record_steps_l_alone() {
    let far = tracked(&pair(&flat(4), "\tinc hl\n", &flat(9)), ON);
    assert_eq!(prologues(&far), 1, "{far}");
    assert!(
        far.contains("\tinc hl\n\tld a, l\n\tadd 4\n\tld l, a\n\tld a, [hl]\n"),
        "{far}"
    );
    assert_eq!(
        prologues(&tracked(&pair(&flat(4), "\tinc hl\n", &flat(9)), OFF)),
        2
    );
    let near = tracked(&pair(&flat(4), "\tinc hl\n", &flat(6)), ON);
    assert!(near.contains("\tinc hl\n\tinc l\n\tld a, [hl]\n"), "{near}");
}

/// Past the largest offset a flat prologue named, or before the pointee,
/// `HL` may be on another page: the step is sixteen bits.
#[test]
fn hl_moved_past_the_record_steps_all_sixteen_bits() {
    // Offset 5 after a prologue for 4: the record may end at 4, the
    // page's last byte.
    let back = tracked(&pair(&flat(4), "\tinc hl\n", &flat(1)), ON);
    assert_eq!(prologues(&back), 1, "{back}");
    assert!(
        back.contains(
            "\tinc hl\n\tld a, l\n\tsub 4\n\tld l, a\n\tjr nc, @+3\n\tdec h\n\tld a, [hl]\n"
        ),
        "{back}"
    );
    let near = tracked(&pair(&flat(4), "\tinc hl\n", &flat(2)), ON);
    assert!(
        near.contains("\tinc hl\n\tdec hl\n\tdec hl\n\tdec hl\n\tld a, [hl]\n"),
        "{near}"
    );
    // Offset -1, before a pointee that may start its page.
    let up = tracked(
        &pair(&flat(2), "\tdec hl\n\tdec hl\n\tdec hl\n", &flat(5)),
        ON,
    );
    assert_eq!(prologues(&up), 1, "{up}");
    assert!(
        up.contains(
            "\tdec hl\n\tld a, l\n\tadd 6\n\tld l, a\n\tjr nc, @+3\n\tinc h\n\tld a, [hl]\n"
        ),
        "{up}"
    );
    assert_eq!(
        prologues(&tracked(
            &pair(&flat(2), "\tdec hl\n\tdec hl\n\tdec hl\n", &flat(5)),
            OFF
        )),
        2
    );
}

/// The carry form leaves A equal to L, as the prologue does; `inc hl`
/// does not. Where the flags are read the prologue stays.
#[test]
fn a_far_step_keeps_a_and_the_flags_where_they_are_read() {
    let a_read = format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld b, a\n\tld a, [hl]\n\tcp 5\n\tret\n",
        wide(4),
        wide(30)
    );
    let on = tracked(&a_read, ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(on.contains("\tinc h\n\tld b, a\n"), "{on}");
    let near = format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld b, a\n\tld a, [hl]\n\tcp 5\n\tret\n",
        wide(4),
        wide(6)
    );
    let on = tracked(&near, ON);
    assert!(
        on.contains("\tinc hl\n\tinc hl\n\tld a, l\n\tld b, a\n"),
        "{on}"
    );
    let carry_read = format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tjr c, S0_B9\n\tld a, [hl]\nS0_B9:\n\tld b, a\n\tret\n",
        wide(4),
        wide(30)
    );
    let on = tracked(&carry_read, ON);
    assert_eq!(prologues(&on), 2, "{on}");
}

/// A field, a branch on it to `S0_B2`, the fall-through block `between`,
/// and at `S0_B2` the next field.
fn diamond(first: &str, between: &str, last: &str) -> String {
    format!(
        "{first}\tld a, [hl]\n\tcp 0\n\tjp z, S0_B2\nS0_B1:\n\tld a, 1\n{between}S0_B2:\n{last}\tld a, [hl]\n\tcp 5\n\tret\n"
    )
}

#[test]
fn a_join_where_every_way_holds_the_pointer_steps_any_distance() {
    let body = diamond(&wide(4), "\tld c, 1\n", &wide(30));
    let on = tracked(&body, ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains("S0_B2:\n\tld a, l\n\tadd 26\n\tld l, a\n\tjr nc, @+3\n\tinc h\n"),
        "{on}"
    );
    let off = tracked(&body, OFF);
    assert!(off.contains("S0_B2:\n\tld hl, $CC00\n"), "{off}");
    // A way in that leaves HL at another offset, or moves it, or writes
    // the pointer: the pointer does not survive the join.
    for between in [
        format!("{}\tld [hl], c\n", wide(10)),
        "\tinc hl\n".to_owned(),
        "\tld a, 7\n\tld [$CC01], a\n".to_owned(),
    ] {
        let on = tracked(&diamond(&wide(4), &between, &wide(30)), ON);
        assert!(on.contains("S0_B2:\n\tld hl, $CC00\n"), "{between}:\n{on}");
    }
}

/// Two ways in at the same offset, each having seen a different largest
/// flat offset: the join keeps the smaller, and the step from offset 5
/// to 9 is still within it.
#[test]
fn a_join_keeps_the_smaller_reach_of_its_ways_in() {
    let body = diamond(
        &format!("{}\tld b, [hl]\n\tinc hl\n", flat(4)),
        &format!("{}\tld [hl], c\n\tdec hl\n", flat(6)),
        &flat(9),
    );
    let on = tracked(&body, ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains("S0_B2:\n\tld a, l\n\tadd 4\n\tld l, a\n"),
        "{on}"
    );
    let off = tracked(&body, OFF);
    assert!(off.contains("S0_B2:\n\tld hl, $CC00\n"), "{off}");
}

/// A loop whose body leaves HL at the offset it came in with: its head
/// steps from there, round the back edge. Where the body writes the
/// pointer, the head's prologue stays. (The count is `and a`, which sets
/// every flag: a `dec b` would leave the bottom prologue's carry live
/// round the loop, liveness reading the flags as one.)
#[test]
fn a_back_edge_that_keeps_the_pointer_steps_at_the_loop_s_head() {
    let lp = |tail: &str| {
        format!(
            "{}\tld a, [hl]\n\tld c, a\n\tld b, 3\nS0_B1:\n{}\tld a, [hl]\n\tld [$C020], a\n{}\tld [hl], c\n{tail}\tld a, b\n\tdec a\n\tld b, a\n\tand a\n\tjr nz, S0_B1\n\tret\n",
            wide(4),
            wide(30),
            wide(4)
        )
    };
    let on = tracked(&lp(""), ON);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains("S0_B1:\n\tld a, l\n\tadd 26\n\tld l, a\n\tjr nc, @+3\n\tinc h\n"),
        "{on}"
    );
    assert!(
        on.contains("\tld a, l\n\tsub 26\n\tld l, a\n\tjr nc, @+3\n\tdec h\n\tld [hl], c\n"),
        "{on}"
    );
    let off = tracked(&lp(""), OFF);
    assert!(off.contains("S0_B1:\n\tld hl, $CC00\n"), "{off}");
    let written = tracked(&lp("\tld a, 7\n\tld [$CC00], a\n"), ON);
    assert!(written.contains("S0_B1:\n\tld hl, $CC00\n"), "{written}");
}
