//! A test's statements whose operands are tokens, not expressions (07 ▸
//! ldh test; part 12 Revision 9T1): `seed N` takes an integer, `sav` and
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
    // The game's rng state is 16 bits (04 ▸ 6, `rng … seeded` the same);
    // today's checker reads no seed, so this is a difference, not a judge's.
    let p = probe("test T \"t\" {\n  seed 65536\n}");
    assert!(p.program.is_none(), "{p:?}");
    assert!(
        p.defects.iter().any(|d| d.contains("a seed past a u16")),
        "{p:?}"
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
