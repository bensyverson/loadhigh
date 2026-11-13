//! A test's statements whose operands are tokens, not expressions (07 ▸
//! ldh test; part 12 Revision 31): `seed N` takes an integer, `sav` and
//! `screen` a string, and `power_cycle` nothing. rpg.ldh's R1, R4 and R5.

use super::core_elab_stmts::probe;
use super::core_elab_stmts::typed;

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn a_seed_is_typed() {
    has(&typed("test T \"t\" {\n  seed 7\n  tick 1\n}"), "seed 7");
}

#[test]
fn a_seed_as_wide_as_a_u16_is_typed() {
    has(&typed("test T \"t\" {\n  seed 65535\n}"), "seed 65535");
}

#[test]
fn a_seed_past_a_u16_is_no_typed_ast() {
    // The game's rng state is 16 bits (04 ▸ 6, `rng … seeded` the same):
    // D-LITERAL-RANGE in both checkers since review rv62 S3, where it was
    // a defect while today's checker read no seed (test_seeds.rs).
    let p = probe("test T \"t\" {\n  seed 65536\n}");
    assert!(p.program.is_none(), "{p:?}");
    assert!(p.defects.is_empty(), "{p:?}");
    assert_eq!(
        p.diags,
        [
            "D-LITERAL-RANGE [65536] 65536 does not fit u16 (max 65535) in seed \
          | write a seed from 1 to 65535"
        ]
    );
}

#[test]
fn power_cycle_is_typed() {
    has(
        &typed("test T \"t\" {\n  power_cycle\n  tick 1\n}"),
        "power_cycle",
    );
}

#[test]
fn sav_keeps_its_path() {
    has(
        &typed("test T \"t\" {\n  sav \"fixtures/one.sav\"\n  power_cycle\n}"),
        "sav \"fixtures/one.sav\"",
    );
}

#[test]
fn screen_keeps_its_path_and_its_masks() {
    has(
        &typed("test T \"t\" {\n  screen \"shot.png\" masking sprites, hud\n}"),
        "screen \"shot.png\" masking sprites, hud",
    );
}

#[test]
fn screen_with_no_masks_keeps_its_path() {
    has(
        &typed("test T \"t\" {\n  screen \"shot.png\"\n}"),
        "screen \"shot.png\"\n",
    );
}
