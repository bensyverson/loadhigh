//! Review rv163's fixes in the lowering (leaf qAXgQS). F2: a fixed-layer
//! write from code the checker cannot place in a scene (an actor's), on
//! a row a scene it runs in does not show, which the interpreter stops at
//! (draw.rs ▸ fixed_rows_shown, FixedRowUndeclared), is refused by name,
//! since its cells are known here. F1: an `await fade` writes its shift
//! in every step (waits.rs ▸ fade_step), a long run of one shift a loop.

use ldh_ir::lir::{Op, Program, Term};
use ldh_lower::LowerError;

use crate::support::lower_text;

const UNSHOWN: &str = "a row a scene it runs in does not show";

fn refused(text: &str) {
    match lower_text("rv163", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(UNSHOWN), "{what}"),
        Err(e) => panic!("refused otherwise: {e}"),
        Ok(_) => panic!("not refused for a row not shown"),
    }
}

fn lowers(text: &str) -> Program {
    lower_text("rv163", text).unwrap_or_else(|e| panic!("{e}"))
}

/// An actor `Doer` running `body`, spawned by a scene with `settings`.
fn actor(settings: &str, body: &str) -> String {
    format!(
        "game Rv163 {{ target: dmg, edition: 1 }}\nvar step: u8 = 0\nactor Doer 8x8 {{\n{body}\n  loop {{ yield }}\n}}\nscene S {{\n{settings}\n  wait 1\n  spawn Doer(pos: (0, 0))\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_menu_down_past_the_box_is_refused() {
    refused(&actor(
        "  messages rows 2 at row 16",
        "  await menu [\"ONE\", \"TWO\", \"THREE\", \"FOUR\"]",
    ));
}

#[test]
fn a_menu_that_fits_the_box_lowers() {
    lowers(&actor(
        "  messages rows 2 at row 16",
        "  await menu [\"ONE\", \"TWO\"]",
    ));
}

#[test]
fn a_menu_at_a_row_above_the_box_is_refused() {
    refused(&actor(
        "  messages rows 2 at row 16",
        "  await menu [\"ONE\", \"TWO\"] at (1, 12)",
    ));
}

#[test]
fn a_text_on_fixed_above_the_box_is_refused() {
    refused(&actor(
        "  messages rows 2 at row 16",
        "  text \"HI\" at (1, 15) on fixed",
    ));
}

#[test]
fn a_text_past_a_top_hud_is_refused() {
    refused(&actor("  hud top 2", "  text \"HI\" at (1, 2)"));
}

#[test]
fn a_text_in_a_top_hud_lowers() {
    lowers(&actor("  hud top 2", "  text \"HI\" at (1, 1)"));
}

#[test]
fn a_text_running_on_past_a_top_huds_last_row_is_refused() {
    // From column 30 of row 1, the map's 32 columns run on into row 2.
    refused(&actor("  hud top 2", "  text \"ABCD\" at (30, 1)"));
}

#[test]
fn a_text_running_on_within_a_top_hud_lowers() {
    lowers(&actor("  hud top 2", "  text \"ABCD\" at (30, 0)"));
}

#[test]
fn a_text_on_fixed_in_a_scene_with_no_fixed_layer_is_refused() {
    refused(&actor("", "  text \"HI\" at (1, 1) on fixed"));
}

fn shades(p: &Program) -> usize {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter(|o| matches!(o, Op::Shade(_)))
        .count()
}

fn waits_of_one(p: &Program) -> usize {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter(|b| matches!(b.term, Term::WaitTicks { n: 1, .. }))
        .count()
}

fn faded(fade: &str) -> Program {
    lowers(&format!(
        "game Rv163 {{ target: dmg, edition: 1 }}\nvar k: u8 = 0\nscene S {{\n  text \"HI\" at (1, 1)\n  {fade}\n  loop {{\n    k += 1\n    yield\n  }}\n}}\nstart S\n"
    ))
}

#[test]
fn a_short_fade_shades_in_every_step() {
    // Runs of 2, 2, 1, 1: each step written out.
    let p = faded("await fade out 6");
    assert_eq!((shades(&p), waits_of_one(&p)), (6, 6));
}

#[test]
fn a_long_fade_shades_in_every_step_through_loops() {
    // Runs of 19, 20, 20 and 1: three loops of one step each, and one
    // step written out.
    let p = faded("await fade out 60");
    assert_eq!((shades(&p), waits_of_one(&p)), (4, 4));
}

#[test]
fn a_fade_with_a_run_past_255_counts_in_two_bytes() {
    use ldh_tables::Scalar;
    let counters = |p: &Program| -> Vec<Scalar> {
        crate::support::scene(p, "S")
            .fields
            .iter()
            .filter(|f| f.name.starts_with("repeat@"))
            .map(|f| f.ty)
            .collect()
    };
    assert_eq!(counters(&faded("await fade out 780")), vec![Scalar::U16]);
    assert_eq!(counters(&faded("await fade out 60")), vec![Scalar::U8]);
    assert!(counters(&faded("await fade out 6")).is_empty());
}
