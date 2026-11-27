//! The register tracker's meet (ldh-gb track/meet.rs; leaf Im7MIu): a
//! label whose every way in is visible, the line before or a forward
//! `jr`/`jp` in its section, and which is named nowhere else, starts from
//! what all its predecessors agree on, so a pointer prologue after an `if`
//! steps `HL` instead of reloading it. Every other label forgets as before:
//! one reached by a back edge, named by a table, a call or another
//! section's text, local or exported, or within reach of an `@`-relative
//! jump. Hand-written code in the scripts' bank as gb_track_ind.rs, with
//! the meet switched on or off by the census (whatever the default); the
//! ROM side is `an_if_on_a_pointer_parameter_agrees_with_the_interpreter`.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// `body` as script sections, tracked with the meet `on` or off, with
/// `others` as the rest of the program's text.
fn tracked_in(body: &str, on: bool, others: &[&str]) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    ldh_gb::track_census(on, || ldh_gb::track_code_in(&code, others)).0
}

fn tracked(body: &str, on: bool) -> String {
    tracked_in(body, on, &[])
}

/// A prologue for the pointer at `$CC00`, offset `k`, on a record that
/// cannot cross a page.
fn flat(k: u8) -> String {
    format!("\tld hl, $CC00\n\tld a, [hl+]\n\tld h, [hl]\n\tadd {k}\n\tld l, a\n")
}

fn prologues(code: &str) -> usize {
    code.matches("\tld hl, $CC00\n").count()
}

/// A field, a branch on it to `S0_B2`, the fall-through block `between`,
/// and at `S0_B2` the next field.
fn diamond(between: &str) -> String {
    format!(
        "{}\tld a, [hl]\n\tcp 0\n\tjp z, S0_B2\nS0_B1:\n{between}S0_B2:\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(5)
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_join_whose_ways_in_all_keep_hl_steps_to_the_next_field() {
    let body = diamond("\tld c, 1\n");
    let on = tracked(&body, true);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(on.contains("S0_B2:\n\tinc l\n\tld a, [hl]\n"), "{on}");
    // Off, every label forgets, as before the meet.
    let off = tracked(&body, false);
    assert_eq!(prologues(&off), 2, "{off}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_way_in_that_moves_hl_or_writes_the_pointer_keeps_the_prologue() {
    for between in [
        "\tld hl, $C000\n\tld [hl], c\n",
        "\tld a, 7\n\tld [$CC00], a\n",
        "\tld a, 7\n\tld [$CC01], a\n",
        "\tcall Elsewhere\n",
        // Another field of the same pointer: the two ways in disagree on L.
        &format!("{}\tld [hl], c\n", flat(6)),
    ] {
        let on = tracked(&diamond(between), true);
        assert!(on.contains("S0_B2:\n\tld hl, $CC00\n"), "{between}:\n{on}");
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_unconditional_jump_or_return_does_not_fall_into_the_next_label() {
    // Only the `jr z` reaches S0_B2: the `ld hl` before `ret` and before
    // `jr S0_B9` never does.
    for end in [
        "\tret\n",
        "\tjr S0_B9\n",
        "\tjp S0_B9\n",
        "\treti\n",
        "\tjp hl\n",
    ] {
        let body = format!(
            "{}\tld a, [hl]\n\tcp 0\n\tjr z, S0_B2\n\tld hl, $C000\n{end}S0_B2:\n{}\tld a, [hl]\n\tcp 5\n\tret\nS0_B9:\n\tret\n",
            flat(4),
            flat(5)
        );
        let on = tracked(&body, true);
        assert_eq!(prologues(&on), 1, "{end}:\n{on}");
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_label_a_later_jump_names_forgets() {
    // A loop: on the way round `HL` is at offset 5, not 4.
    let body = format!(
        "{}\tld a, [hl]\n\tcp 0\n\tjp z, S0_B2\nS0_B1:\n\tld c, 1\nS0_B2:\n{}\tld a, [hl]\n\tcp 5\n\tjp nz, S0_B2\n\tret\n",
        flat(4),
        flat(5)
    );
    let on = tracked(&body, true);
    assert_eq!(prologues(&on), 2, "{on}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_label_named_anywhere_else_forgets() {
    let body = diamond("\tld c, 1\n");
    // A table, a call, a resume address, another section's jump.
    for named in [
        "\nSECTION \"d\", ROM0\n\tdw S0_B2\n",
        "\nSECTION \"u\", ROMX, BANK[1]\nS1_B0:\n\tcall S0_B2\n\tret\n",
        "\nSECTION \"u\", ROMX, BANK[1]\nS1_B0:\n\tld a, LOW(S0_B2)\n\tret\n",
        "\nSECTION \"u\", ROMX, BANK[1]\nS1_B0:\n\tjp S0_B2\n",
    ] {
        let on = tracked(&format!("{body}{named}"), true);
        assert!(on.contains("S0_B2:\n\tld hl, $CC00\n"), "{named}:\n{on}");
    }
    // Named only in the rest of the program (a trampoline, the runtime, a
    // data table emitted after the code).
    let on = tracked_in(&body, true, &["\tjp S0_B2\n"]);
    assert!(on.contains("S0_B2:\n\tld hl, $CC00\n"), "{on}");
    // A name that only contains it is another label.
    let on = tracked_in(&body, true, &["\tjp S0_B20\n\tdw XS0_B2\n"]);
    assert_eq!(prologues(&on), 1, "{on}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_local_or_exported_label_forgets() {
    for label in [".b2", "S0_B2:"] {
        let name = label.trim_end_matches(':');
        let body = format!(
            "{}\tld a, [hl]\n\tcp 0\n\tjp z, {name}\n\tld c, 1\n{label}:\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
            flat(4),
            flat(5)
        );
        let on = tracked(&body, true);
        assert_eq!(prologues(&on), 2, "{label}:\n{on}");
    }
}

/// The hidden predecessor: `jr z, @+6` lands on `S0_B1` past the `ld hl`
/// and the load, so on that way `A` is not `[$C200]`, though the only way
/// in a label names, the line before, says it is. A `jr nz, @-7` lands on
/// `S0_B1` from below, where `[$C200]` is no longer 1.
#[test]
fn a_label_an_at_relative_jump_may_land_on_forgets() {
    let ahead = "\tld hl, $C100\n\tjr z, @+6\n\tld hl, $C200\n\tld a, [hl]\nS0_B1:\n\tld a, [$C200]\n\tld [$C300], a\n\tret\n";
    let on = tracked(ahead, true);
    assert!(on.contains("S0_B1:\n\tld a, [$C200]\n"), "{on}");
    let behind = "\tld a, 1\n\tld [$C200], a\nS0_B1:\n\tld a, [$C200]\n\tinc a\n\tld [$C200], a\n\tjr nz, @-7\n\tret\n";
    let on = tracked(behind, true);
    assert!(on.contains("S0_B1:\n\tld a, [$C200]\n"), "{on}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_bytes_and_registers_survive_only_where_every_way_in_agrees() {
    // Both ways in hold `[$C010]` in A; the jump leaves it in `[$C020]`
    // too, but the line before has stored B there since.
    let body = "\tld a, [$C010]\n\tld [$C020], a\n\tcp 0\n\tjp z, S0_B2\nS0_B1:\n\tld hl, $C020\n\tld [hl], b\nS0_B2:\n\tld a, [$C010]\n\tld [$C030], a\n\tld a, [$C020]\n\tld [$C040], a\n\tret\n";
    let on = tracked(body, true);
    assert!(!on.contains("S0_B2:\n\tld a, [$C010]\n"), "{on}");
    assert!(on.contains("\tld a, [$C020]\n\tld [$C040], a\n"), "{on}");
}

/// The emitted code of a record parameter read after `if`s: fewer
/// prologues with the meet than without.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_meet_removes_prologues_after_an_if() {
    let count = |on: bool| {
        let (asm, rows) = ldh_gb::track_census(on, || lowered("gbtrack-meet-shape", PROGRAM));
        assert!(!rows.is_empty(), "the census ran on this thread");
        let asm = asm.expect("emits").1;
        asm.matches("\tld a, [hl+]\n\tld h, [hl]\n").count()
    };
    let (on, off) = (count(true), count(false));
    assert!(on < off, "{on} prologues with the meet, {off} without");
}

const PROGRAM: &str = r"game GbTrackMeet { target: dmg, edition: 1 }
record Voice { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, e: u8 = 5 }
var vs: Voice[4]
var ws: Voice[4]
var t: u8 = 0
var sum: u8 = 0
proc poke(inout w: Voice, k: u8) {
  w.a = w.a +% 5
  w.e = w.e +% w.a
  w.b = w.b +% k
  w.c = w.c +% w.e
  w.d = w.d +% w.b
  w.e = w.e +% w.c
  w.a = w.a +% w.d
}
proc tend(inout v: Voice, k: u8) {
  if v.a > 3 {
    v.b = v.b +% 1
  }
  v.c = v.c +% v.b
  if k & 1 == 0 {
    v.a = v.a +% k
  } else {
    poke(&ws[(k + 1) & 3], k)
    v.b = v.b +% ws[k & 3].a
  }
  v.d = v.d +% v.a +% v.c
  if v.d > 100 {
    v.d = 0
  } else {
    v.e = v.e +% 1
  }
  for i in 0..3 {
    if v.b > i {
      v.c = v.c +% 1
    }
  }
  v.a = v.a +% v.d +% v.e
}
scene S {
  every frame {
    tend(&vs[t & 3], t)
    sum = sum +% vs[t & 3].d +% vs[t & 3].c +% ws[t & 3].e
    t += 1
  }
  loop { yield }
}
start S
";

/// The module's smoke: `if`s on a record parameter's fields, a branch that
/// calls a routine writing another array's element, a loop, built with
/// the meet on and run against the interpreter.
#[test]
fn an_if_on_a_pointer_parameter_agrees_with_the_interpreter() {
    let ((), rows) = ldh_gb::track_census(true, || must_agree("gbtrack-meet", PROGRAM, &ticks(60)));
    assert!(!rows.is_empty(), "the census ran on this thread");
}

/// The numbers a meet mints for registers its ways in disagree on are past
/// every number the section has used (`s.next = s.next.max(next)`): after
/// the join `B` holds a fresh number, and a byte loaded later must get a
/// number of its own, or a reload of it would be rewritten as `ld a, b`.
#[test]
fn a_number_minted_by_a_meet_is_not_reused_by_the_next_load() {
    let body = "\tcp 0\n\tjp z, S0_B2\n\tld b, 1\nS0_B2:\n\tld a, [$C100]\n\tld a, [$C200]\n\tld a, [$C100]\n\tld [$C300], a\n\tret\n";
    let on = tracked(body, true);
    assert!(on.contains("\tld a, [$C200]\n\tld a, [$C100]\n"), "{on}");
}

/// A jump's state is taken before the jump's own effect: after an
/// unconditional `jp` the line forgets everything, but the label it names
/// starts from what the jump saw.
#[test]
fn a_label_only_an_unconditional_jump_reaches_starts_from_what_it_saw() {
    let body = "\tld a, [$C010]\n\tjp S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    let on = tracked(body, true);
    assert!(on.contains("S0_B2:\n\tld [$C020], a\n"), "{on}");
}
