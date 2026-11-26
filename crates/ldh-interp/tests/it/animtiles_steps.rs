//! Background tile animation (04 §7 ▸ Background tile animation, Rate
//! and offset; leaf nAfYnz): the tile data a base holds after each tick,
//! seen through the screen a companion is handed as a test ends
//! (companion.rs ▸ `look`), where each cell of an animated base is the
//! frame its tile data holds.

use ldh_interp::{
    Cell, Companion, Control, Placement, RomOutcome, STEPS_PER_TICK, TestOptions, run_tests_placed,
};
use ldh_ir::{Button, TraceRecord};

use crate::support::{check, parse_clean};

const LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" }
}"#;

/// A machine that agrees with every record and keeps what a look hands it.
struct Looking {
    layout: ldh_ir::Layout,
    cells: Vec<(u16, Option<Cell>)>,
}

impl Companion for Looking {
    fn layout(&self) -> &ldh_ir::Layout {
        &self.layout
    }
    fn begin(&mut self, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn tick(&mut self, _: &[Button], _: &TraceRecord, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn look(&mut self, _: u32, cells: Vec<(u16, Option<Cell>)>) -> Result<(), RomOutcome> {
        self.cells = cells;
        Ok(())
    }
}

/// `tiles ts` kinds: 0 grass, 1 w1 (the base), 2 w2, 3 w3, 4 t1 (a second
/// base), 5 t2. The map's cells at row 0: grass, w1, t1.
fn game(animations: &str, ticks: u32) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         tiles ts (grass, w1, w2, w3, t1, t2)\n\
         {animations}\n\
         map m cell 8 tiles ts legend {{ '.': grass, 'w': w1, 't': t1 }} \"\"\"\n.wt\n\"\"\"\n\
         scene S {{\n  map m\n  loop {{ yield }}\n}}\nstart S\n\
         test T \"runs\" {{\n  tick {ticks}\n}}\n"
    )
}

/// The kinds the first row's three cells draw as after a test of `ticks`
/// ticks.
fn row(animations: &str, ticks: u32) -> Vec<u16> {
    let parses = parse_clean("t.ldh", &game(animations, ticks));
    let checked = check(&parses);
    let mut rom = Looking {
        layout: ldh_ir::Layout::from_json(LAYOUT).unwrap(),
        cells: Vec::new(),
    };
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let reports = run_tests_placed(
        &checked,
        &options,
        &Placement::default(),
        &|_: &str, _: &str| Err("no files".to_owned()),
        &mut || Control::Go,
        Some(&mut rom),
    )
    .unwrap()
    .reports;
    assert_eq!(reports[0].rom, Some(RomOutcome::Agreed), "{reports:?}");
    (0..3)
        .map(|c| {
            let a = 0x9800 + c;
            match rom.cells.iter().find(|(x, _)| *x == a) {
                Some((_, Some(Cell::Tile { kind, .. }))) => *kind,
                other => panic!("cell {a:#x}: {other:?}"),
            }
        })
        .collect()
}

#[test]
fn a_base_shows_frame_0_until_its_first_step_then_each_frame_in_turn() {
    // every 2, offset 0: the first step is at the scene's tick 2. A test
    // of n ticks has run the scene's ticks s = 0 to n - 1.
    let a = "animtiles w (w1, w2, w3) every 2";
    let shown: Vec<u16> = (1..=8).map(|n| row(a, n)[1]).collect();
    // w1 until s = 2, w2 from 2, w3 from 4, w1 from 6.
    assert_eq!(shown, [1, 1, 2, 2, 3, 3, 1, 1]);
}

#[test]
fn the_map_is_untouched_and_a_kind_that_is_no_base_never_changes() {
    let a = "animtiles w (w1, w2) every 1";
    for n in 1..=4 {
        let r = row(a, n);
        assert_eq!(r[0], 0, "grass is no base");
        assert_eq!(r[2], 4, "t1 is no base here");
    }
}

#[test]
fn two_declarations_step_in_their_own_rate_with_the_offset_the_rule_gives() {
    // every 2 (k = 0, o = 0) beside every 4 (k = 1, o = 1; gcd 2): the
    // second steps where (s + 1) mod 4 = 0, at s = 3, 7.
    let a = "animtiles w (w1, w2) every 2\nanimtiles t (t1, t2) every 4";
    let w: Vec<u16> = (1..=8).map(|n| row(a, n)[1]).collect();
    let t: Vec<u16> = (1..=8).map(|n| row(a, n)[2]).collect();
    assert_eq!(w, [1, 1, 2, 2, 1, 1, 2, 2]);
    assert_eq!(t, [4, 4, 4, 5, 5, 5, 5, 4]);
}

#[test]
fn several_bases_in_one_declaration_step_on_the_same_tick() {
    let a = "animtiles both (w1, w2) (t1, t2) every 3";
    for n in 1..=7 {
        let r = row(a, n);
        let w = r[1] == 2;
        let t = r[2] == 5;
        assert_eq!(w, t, "tick {n}: {r:?}");
    }
    assert_eq!(row(a, 4)[1], 2, "stepped at s = 3, after 4 ticks");
    assert_eq!(row(a, 3)[1], 1, "not yet at s = 2");
}

#[test]
fn a_repeated_frame_holds_its_kind_and_writes_nothing_new() {
    // (w1, w1, w2) every 2: the step at s = 2 shows w1 again, s = 4 w2.
    let a = "animtiles w (w1, w1, w2) every 2";
    let shown: Vec<u16> = (1..=6).map(|n| row(a, n)[1]).collect();
    assert_eq!(shown, [1, 1, 1, 1, 2, 2]);
}
