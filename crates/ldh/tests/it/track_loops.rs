//! The register tracker on the forward solver (ldh-gb track.rs, sm83
//! dataflow.rs; leaf g1BPEM): a label a later jump reaches starts from the
//! fixpoint of what reaches it, keeping only what every way round agrees
//! on; `HL` followed through `inc hl`; liveness from the backward solver.
//! Each switch is tested on its own, against the tracker with it off.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ALL: Switches = Switches {
    meet: true,
    loops: true,
    relations: true,
    hl_steps: true,
    reoffset: true,
    live_flow: true,
    ..Switches::OFF
};

const LOOPS: Switches = Switches {
    meet: true,
    loops: true,
    relations: false,
    hl_steps: false,
    reoffset: false,
    live_flow: false,
    ..Switches::OFF
};

const MEET: Switches = Switches {
    meet: true,
    loops: false,
    relations: false,
    hl_steps: false,
    reoffset: false,
    live_flow: false,
    ..Switches::OFF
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

fn prologues(code: &str) -> usize {
    code.matches("\tld hl, $CC00\n").count()
}

#[test]
fn a_byte_no_turn_of_the_loop_changes_is_known_at_its_head() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tld c, 3\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tdec c\n\tjr nz, S0_B1\n\tret\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld [$C020], a\n"), "{on}");
    let off = tracked(body, MEET);
    assert!(off.contains("S0_B1:\n\tld a, [$C010]\n"), "{off}");
}

#[test]
fn a_byte_the_loop_changes_is_not_known_at_its_head() {
    // Known on the way in, but each turn adds one to it.
    let body = "\tld a, 1\n\tld [$C010], a\n\tld c, 3\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tld hl, $C010\n\tinc [hl]\n\tdec c\n\tjr nz, S0_B1\n\tret\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld a, [$C010]\n"), "{on}");
}

/// The number the loop mints for `[$C011]` after `inc [hl]` is another
/// value each turn; if it were taken for the number `B` has held since
/// the way in, the head's load would become `ld a, b`.
#[test]
fn a_number_minted_inside_the_loop_does_not_survive_to_its_head() {
    let body = "\tld a, [$C011]\n\tld b, a\n\tld c, 3\nS0_B1:\n\tld a, [$C011]\n\tld [$C020], a\n\tld hl, $C011\n\tinc [hl]\n\tld a, [$C011]\n\tld [$C021], a\n\tdec c\n\tjr nz, S0_B1\n\tret\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld a, [$C011]\n"), "{on}");
    assert!(!on.contains("ld a, b"), "{on}");
}

/// A register the loop leaves alone keeps what it held on the way in,
/// though the loop mints numbers for the others.
#[test]
fn a_register_no_turn_changes_keeps_its_value_at_the_head() {
    let body = "\tld a, [$C011]\n\tld b, a\n\tld c, 3\nS0_B1:\n\tld a, [$C012]\n\tld [$C011], a\n\tld a, [$C030]\n\tld a, [$C011]\n\tld [$C020], a\n\tdec c\n\tjr nz, S0_B1\n\tld a, [$C011]\n\tld [$C021], a\n\tret\n";
    // In the loop `[$C011]` is `[$C012]`, held in no register after the
    // load of `[$C030]`; B is not it.
    let on = tracked(body, LOOPS);
    assert!(!on.contains("ld a, b"), "{on}");
}

/// The lowering places a join before a block that jumps to it: the jump
/// is backward in the text but closes no loop.
#[test]
fn a_join_the_block_order_placed_first_starts_from_its_one_way_in() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tjp S0_B2\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\nS0_B2:\n\tld b, 2\n\tjp S0_B1\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld [$C020], a\n"), "{on}");
    let off = tracked(body, MEET);
    assert!(off.contains("S0_B1:\n\tld a, [$C010]\n"), "{off}");
}

/// Joins the block order placed backwards, eighty deep: each block jumps
/// to the one before it in the text. In reverse postorder from the
/// section's entries one sweep settles them; in text order each sweep
/// would carry the fact one block further, past the solver's cap, and the
/// section would be solved with loops off, where every block forgets.
#[test]
fn a_chain_the_block_order_placed_backwards_settles_in_reverse_postorder() {
    let n = 80;
    let mut body = format!("\tld a, 1\n\tld [$C010], a\n\tjp P{n}\n");
    body += "P1:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    for k in 2..=n {
        body += &format!("P{k}:\n\tld b, {k}\n\tjp P{}\n", k - 1);
    }
    let on = tracked(&body, LOOPS);
    assert!(on.contains("P1:\n\tld [$C020], a\n"), "{on}");
}

/// Blocks only each other reach, never the section's entries, are dead:
/// they send nothing, so the live join they jump to keeps what its one
/// live way in knows. Run from nothing, they would make it forget.
#[test]
fn dead_blocks_do_not_weaken_the_join_they_jump_to() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tjp L\nD1:\n\tjp D2\nD2:\n\tjp z, D1\n\tjp L\nL:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("L:\n\tld [$C020], a\n"), "{on}");
}

/// The pointer's `HL` round a loop: each turn starts with `HL` at offset
/// 4, so the prologue for offset 5 steps it; the loop's second prologue
/// leaves `HL` at 6 on the way round, and the head must not believe 4.
#[test]
fn a_pointer_the_loop_moves_is_not_known_at_its_head() {
    let body = format!(
        "{}\tld c, 3\nS0_B1:\n{}\tld a, [hl]\n\tld [$C020], a\n{}\tld [hl], c\n\tdec c\n\tjr nz, S0_B1\n\tret\n",
        flat(4),
        flat(5),
        flat(6)
    );
    let on = tracked(&body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld hl, $CC00\n"), "{on}");
}

/// A label also reached from somewhere unseen still forgets, a loop's or
/// not: a table names it.
#[test]
fn a_loop_head_a_table_names_forgets() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tld c, 3\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tdec c\n\tjr nz, S0_B1\n\tret\n\nSECTION \"d\", ROM0\n\tdw S0_B1\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld a, [$C010]\n"), "{on}");
}

/// A call in the loop's body forgets everything, so nothing survives the
/// way round.
#[test]
fn a_call_in_the_loop_body_reaches_its_head_as_nothing() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tld c, 3\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tcall Elsewhere\n\tdec c\n\tjr nz, S0_B1\n\tret\n";
    let on = tracked(body, LOOPS);
    assert!(on.contains("S0_B1:\n\tld a, [$C010]\n"), "{on}");
}

const RELATIONS: Switches = Switches {
    relations: true,
    ..MEET
};

/// Each way into `S0_B2` loads `[$C010]` into A, under numbers of its own:
/// the meet keeps that A is the byte.
#[test]
fn a_byte_each_way_in_loaded_alike_is_known_at_the_join() {
    let body = "\tcp 0\n\tjr z, S0_B2\n\tld a, [$C010]\n\tld b, 1\n\tjr S0_B3\nS0_B2:\n\tld a, [$C010]\nS0_B3:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    let on = tracked(body, RELATIONS);
    assert!(on.contains("S0_B3:\n\tld [$C020], a\n"), "{on}");
    let off = tracked(body, MEET);
    assert!(off.contains("S0_B3:\n\tld a, [$C010]\n"), "{off}");
}

/// Equal on one way and not the other is no relation: A is `[$C010]`
/// where the jump came from, `[$C011]` on the way past it.
#[test]
fn a_relation_one_way_in_lacks_is_dropped() {
    let body = "\tcp 0\n\tjr z, S0_B2\n\tld a, [$C010]\n\tld a, [$C011]\n\tjr S0_B3\nS0_B2:\n\tld a, [$C010]\nS0_B3:\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    let on = tracked(body, RELATIONS);
    assert!(on.contains("S0_B3:\n\tld a, [$C010]\n"), "{on}");
}

/// Two loops, one inside the other: the inner head is reached from the
/// outer body and its own back edge; a byte only the outer loop changes
/// is known in the inner one but not at the outer head. The outer body
/// loads it under a new number each time round the outer loop, so the
/// inner head keeps it only by relation.
#[test]
fn nested_loops_keep_what_each_way_round_agrees_on() {
    let body = "\tld a, 1\n\tld [$C010], a\n\tld b, 2\nS0_B1:\n\tld a, [$C010]\n\tld [$C020], a\n\tld c, 3\nS0_B2:\n\tld a, [$C010]\n\tld [$C021], a\n\tdec c\n\tjr nz, S0_B2\n\tld hl, $C010\n\tinc [hl]\n\tdec b\n\tjr nz, S0_B1\n\tret\n";
    let on = tracked(body, ALL);
    assert!(on.contains("S0_B1:\n\tld a, [$C010]\n"), "{on}");
    assert!(on.contains("S0_B2:\n\tld [$C021], a\n"), "{on}");
}

/// `jr z, @+3` skips the `ld b, a` on one way: after the landing `B` is not
/// `A` (so not the byte A was stored to), whatever the fall-through says.
#[test]
fn a_relative_jump_s_landing_does_not_keep_what_only_the_fall_through_did() {
    let body = "\tld a, [$C030]\n\tcp 0\n\tjr z, @+3\n\tld b, a\n\tld [$C010], a\n\tld a, [$C011]\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    for sw in [MEET, ALL] {
        let on = tracked(body, sw);
        assert!(!on.contains("ld a, b"), "{sw:?}:\n{on}");
    }
}

/// A rewrite inside a relative jump's reach would move where it lands:
/// the second load of `[$C010]` is the jump's last 3 bytes.
#[test]
fn nothing_inside_a_relative_jump_s_reach_is_rewritten() {
    let body = "\tld a, [$C010]\n\tcp 0\n\tjr z, @+8\n\tld a, [$C010]\n\tld a, [$C010]\n\tld [$C020], a\n\tret\n";
    for sw in [MEET, ALL] {
        let on = tracked(body, sw);
        assert_eq!(on.matches("\tld a, [$C010]\n").count(), 3, "{sw:?}:\n{on}");
    }
}

const HL: Switches = Switches {
    meet: true,
    loops: false,
    relations: false,
    hl_steps: true,
    reoffset: false,
    live_flow: false,
    ..Switches::OFF
};

#[test]
fn a_prologue_after_inc_hl_steps_hl_from_where_it_moved() {
    let body = format!(
        "{}\tld a, [hl]\n\tld [$C020], a\n\tinc hl\n\tld a, [hl]\n\tld [$C021], a\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(6)
    );
    let on = tracked(&body, HL);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains("\tld [$C021], a\n\tinc hl\n\tld a, [hl]\n\tcp 5\n"),
        "{on}"
    );
    let off = tracked(&body, MEET);
    assert_eq!(prologues(&off), 2, "{off}");
}

#[test]
fn a_prologue_after_dec_hl_steps_hl_back() {
    let body = format!(
        "{}\tld a, [hl]\n\tld [$C020], a\n\tdec hl\n\tdec hl\n{}\tld a, [hl]\n\tcp 5\n\tret\n",
        flat(4),
        flat(3)
    );
    let on = tracked(&body, HL);
    assert_eq!(prologues(&on), 1, "{on}");
    assert!(
        on.contains("\tdec hl\n\tdec hl\n\tinc hl\n\tld a, [hl]\n"),
        "{on}"
    );
}

/// After `inc hl` the pointee may have crossed a page, so the step to
/// another offset is 16 bits or none: past three `inc hl`s the prologue
/// stays, and so it does where the pointer's cell or `L` changed.
#[test]
fn hl_after_inc_hl_steps_by_whole_pairs_only_and_drops_where_it_changes() {
    for (between, next) in [
        ("", 9),
        ("\tld a, 7\n\tld [$CC00], a\n", 6),
        ("\tld a, 7\n\tld [$CC01], a\n", 6),
        ("\tinc l\n", 6),
        ("\tld a, [hl+]\n", 6),
    ] {
        let body = format!(
            "{}\tld a, [hl]\n\tinc hl\n{between}{}\tld a, [hl]\n\tcp 5\n\tret\n",
            flat(4),
            flat(next)
        );
        let on = tracked(&body, HL);
        assert_eq!(prologues(&on), 2, "{between} {next}:\n{on}");
    }
}

const LIVE: Switches = Switches {
    meet: true,
    loops: false,
    relations: false,
    hl_steps: false,
    reoffset: false,
    live_flow: true,
    ..Switches::OFF
};

/// A1 for offset 3 after A1 for offset 2: `inc l`, and `ld a, l` only when
/// A is read before it is next written.
fn a1(k: u8) -> String {
    format!("\tld h, d\n\tld a, e\n\tadd {k}\n\tld l, a\n")
}

#[test]
fn cp_a_does_not_read_a() {
    let body = format!(
        "{}\tld [hl], b\n{}\tcp a\n\tld a, 5\n\tld [hl], a\n\tret\n",
        a1(2),
        a1(3)
    );
    let on = tracked(&body, LIVE);
    assert!(on.contains("\tinc l\n\tcp a\n"), "{on}");
    let off = tracked(&body, MEET);
    assert!(off.contains("\tinc l\n\tld a, l\n\tcp a\n"), "{off}");
}

/// The look-ahead used to stop at a jump to a label that is no LIR
/// block's; the solver reads on at the label.
#[test]
fn liveness_reads_on_through_a_jump_to_a_label_of_the_section() {
    let body = format!(
        "{}\tld [hl], b\n{}\tld [hl], c\n\tjr Tail\nS0_B1:\n\tret\nTail:\n\txor a\n\tld [hl], a\n\tret\n",
        a1(2),
        a1(3)
    );
    let on = tracked(&body, LIVE);
    assert!(on.contains("\tld [hl], b\n\tinc l\n\tld [hl], c\n"), "{on}");
    let off = tracked(&body, MEET);
    assert!(off.contains("\tld [hl], b\n\tld h, d\n"), "{off}");
}

/// The same look-ahead into a loop: the head the jump reaches reads the
/// carry the second A1's `add` sets, so the `add` stays.
#[test]
fn liveness_through_a_jump_back_finds_a_read_at_the_head() {
    let body = format!(
        "{}\tld [hl], b\nTop:\n\tjr c, Out\n\tld [hl], b\n{}\tld [hl], c\n\tjr Top\nOut:\n\tret\n",
        a1(3),
        a1(3)
    );
    let on = tracked(&body, ALL);
    assert_eq!(on.matches("\tadd 3\n").count(), 2, "{on}");
}

/// No section of a fixture program or an example game finds no fixpoint
/// with loops on (which would solve it again with loops off, silently):
/// review rv-solver F1 found the platformer's `move_y` did.
#[test]
fn no_fixture_program_or_example_game_falls_back_to_loops_off() {
    let fell = crate::asm_corpus::fallbacks();
    assert!(fell.is_empty(), "{}", fell.join("\n"));
}
