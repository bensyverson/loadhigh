//! A `seamless` scene's first tick (leaf 3677ry, review rv86b F1 and F2):
//! 04 §7 ▸ Scene start ▸ Tile data under `seamless` ▸ The order (Revision
//! 24) queues the new scene's map draw whole ahead of that tick's own
//! writes, and that tick's whole group drains in order over as many ticks
//! as it takes, exempt from the over-B rule and counting no tear; how the
//! draw is shaped is question 456. And the write that no drain could
//! apply is an error only in a tick drained against B (question 453 (b)).
//! Expected values are worked by hand on the `dmg` profile (B = 170,
//! E = 5, H = 8; the hardware map is 32 by 32 tiles).

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn shaped(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    run_shaped(
        &files,
        &input(ticks, &[]),
        TraceShape {
            display: true,
            ..TraceShape::default()
        },
    )
}

/// `(backlog.visible, tear)` after each tick.
fn queue(src: &str, ticks: u32) -> Vec<(u32, u32)> {
    shaped(src, ticks)
        .unwrap()
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

/// A map named `m` of `rows` rows of `cols` cells, of size `cell`.
fn map(cell: u8, cols: usize, rows: usize, storage: &str) -> String {
    let row = ".".repeat(cols);
    let rows = vec![row; rows].join("\n");
    format!("map m cell {cell} {storage} legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n")
}

/// Scene A goes seamless to B in tick 1; B shows `m` and runs `body` in
/// its first tick (tick 2).
fn to_b(map_decl: &str, b_settings: &str, body: &str) -> String {
    format!(
        "{GAME}{map_decl}scene A {{\n  wait 1\n  goto B seamless\n}}\n\
         scene B {b_settings}{{\n  map m\n{body}  wait 20\n}}\nstart A\n"
    )
}

fn texts(n: usize, glyphs: usize) -> String {
    let s = "x".repeat(glyphs);
    (0..n)
        .map(|i| format!("  text \"{s}\" at (0, {})\n", 3 * i))
        .collect()
}

/// 04's own figure: 18 rows of 20 are 450, three ticks. The group is H
/// and eighteen entries of 25: 8 + 6 × 25, then 6 × 25 twice.
#[test]
fn a_screen_sized_map_draws_over_three_ticks() {
    let src = to_b(&map(8, 20, 18, "ram"), "", "");
    assert_eq!(queue(&src, 5), [(0, 0), (0, 0), (300, 0), (150, 0), (0, 0)]);
}

/// A `cell 16` map's cell row is two tile rows of twice its cells: 9 rows
/// of 10 cells draw as 04's 18 rows of 20 tiles.
#[test]
fn a_cell_16_map_draws_by_tile_rows() {
    let src = to_b(&map(16, 10, 9, "ram"), "", "");
    assert_eq!(queue(&src, 5), [(0, 0), (0, 0), (300, 0), (150, 0), (0, 0)]);
}

/// A scene with no map draws nothing, as the plain start does: the screen
/// is not cleared (question 456 (b), rulings ▸ Eighty-eighth round 5).
///
/// (Leaf iceFHK: this was `a_scene_with_no_map_clears_the_hardware_map`,
/// expecting the hardware map cleared whole, 8 + 32 × 37 over seven ticks,
/// `[(0, 0), (0, 0), (1036, 0), (888, 0)]`; the ruling reversed that.)
#[test]
fn a_scene_with_no_map_draws_nothing() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n  goto B seamless\n}}\nscene B {{\n  wait 20\n}}\nstart A\n"
    );
    assert_eq!(queue(&src, 4), [(0, 0), (0, 0), (0, 0), (0, 0)]);
}

/// The tick's own writes queue behind the draw in the same group, and the
/// group never tears, though it is cut at every drain and is not opted in.
#[test]
fn the_first_ticks_own_writes_drain_behind_the_draw_without_a_tear() {
    let src = to_b(&map(8, 20, 18, "ram"), "", &texts(3, 60));
    // Items: 8, 18 × 25, 3 × 65.
    assert_eq!(
        queue(&src, 7),
        [
            (0, 0),
            (0, 0),
            (495, 0),
            (345, 0),
            (195, 0),
            (65, 0),
            (0, 0)
        ]
    );
}

/// A later tick's group behind the exempt one is under the rule again: a
/// drain that applies part of it is a tear, an error outside `allow tear`.
#[test]
fn the_next_ticks_group_behind_the_draw_can_tear() {
    // Tick 2's group is 8 + 450; tick 3 writes three texts (8 + 195).
    // Tick 3's drain applies 150 of the draw; tick 4's the last 150 and
    // tick 3's header alone (lag, not a tear); tick 5's two texts, stopping
    // inside tick 3's group.
    let src = to_b(
        &map(8, 20, 18, "ram"),
        "",
        &format!("  wait 1\n{}", texts(3, 60)),
    );
    match shaped(&src, 7) {
        Err(RunError::Debug {
            tick: 5,
            check: DebugCheck::UnallowedTear,
        }) => {}
        other => panic!("expected the tear's debug check at tick 5, got {other:?}"),
    }
}

/// An entry charged past B in the first tick could never drain, exempt
/// group or not; a text of 170 glyphs stops first now, with
/// `text_too_long` (leaf xYDHN2, question 862 (b); this asserted
/// `WriteOverBudget`, which no text reaches since 128 glyphs and H are
/// within B).
#[test]
fn an_entry_past_b_in_the_first_tick_is_still_an_error() {
    let src = to_b(&map(8, 20, 18, "ram"), "", &texts(1, 170));
    match shaped(&src, 4) {
        Err(RunError::Debug {
            tick: 2,
            check: DebugCheck::DrawnTooLong { glyphs: 170, .. },
        }) => {}
        other => panic!("expected the write's debug check at tick 2, got {other:?}"),
    }
}

/// A `double` map's draw goes to its back buffer and flips (04), on the
/// lane that is not built (question 450).
#[test]
fn a_double_map_draw_is_unsupported() {
    let src = to_b(&map(8, 20, 18, "ram double"), "", "");
    match shaped(&src, 4) {
        Err(RunError::Unsupported(u)) => assert!(u.what.contains("double"), "{u:?}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// A map wider than the hardware's needs the camera streamer to draw.
#[test]
fn a_map_larger_than_the_hardware_map_is_unsupported() {
    let src = to_b(&map(8, 33, 18, "ram"), "", "");
    match shaped(&src, 4) {
        Err(RunError::Unsupported(u)) => assert!(u.what.contains("streamer"), "{u:?}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// F2: the new scene's first tick after a plain `goto` is flushed with the
/// display off, so a group no drain could apply is applied there: three
/// texts of 128 glyphs and H, 407, past B (leaf xYDHN2: one text of 170
/// glyphs, past question 862 (b)'s 128).
#[test]
fn an_entry_past_b_in_a_plain_starts_first_tick_is_flushed() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n  goto B\n}}\nscene B {{\n{}  wait 9\n}}\nstart A\n",
        texts(3, 128)
    );
    assert_eq!(queue(&src, 4), [(0, 0); 4]);
}

/// A plain start keeps no seamless draw: the scene after a cut draws with
/// the display off.
#[test]
fn a_plain_goto_queues_no_draw() {
    let src = format!(
        "{GAME}{}scene A {{\n  wait 1\n  goto B\n}}\nscene B {{\n  map m\n  wait 9\n}}\nstart A\n",
        map(8, 20, 18, "ram")
    );
    assert_eq!(queue(&src, 4), [(0, 0); 4]);
}
