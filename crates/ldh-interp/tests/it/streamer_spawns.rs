//! Spawn points in a map wider than the screen (05 ▸ Spawn points in
//! maps; specs ▸ 6, X4): each point is armed, live or spent. A point
//! spawns when its cell enters the activation band, 2 tiles past either
//! edge of the screen, as the camera moves (the band at camera 0 at the
//! scene's start); its actor is despawned once wholly 4 tiles past the
//! left or the right edge (question 728), the point armed again; a `kill`
//! by the game spends it. The
//! points entering in one tick spawn in legend order, a full pool makes
//! none and leaves the point armed, and a scene start makes a new table.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::support::{input, parse_clean, run};
use crate::waits::outcomes;

/// A 64-column map, one row per entry of `rows` (each padded with `.` to
/// 64), whose `w` cells spawn `W` into `ws`, a pool of `cap`; the scene
/// sets the camera to `cx` every tick, after the test's `set`s.
fn program(rows: &[&str], cap: u8, rest: &str) -> String {
    let grid: Vec<String> = rows.iter().map(|r| format!("{r:.<64}")).collect();
    format!(
        "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {{
  dead: bool = false
  wait until dead
  kill
}}
pool ws: W[{cap}]
map wide cell 8 edits 1 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
var cx: px = 0
scene Level {{
  map wide
  every frame {{ camera.x = cx }}
  wait 9999
}}
start Level
{rest}",
        grid.join("\n")
    )
}

fn all_pass(src: &str) {
    for (name, outcome) in outcomes(src) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

/// Points at columns 2, 21, 22 and 40 of row 0.
const ROW: &str = "..w..................ww.................w";

#[test]
fn the_points_in_the_band_spawn_at_the_scenes_start() {
    all_pass(&program(
        &[ROW],
        4,
        "test T \"start\" in Level {
  expect any(ws, it.pos.x == 16)
  expect any(ws, it.pos.x == 168)
  expect !any(ws, it.pos.x == 176)
  expect !any(ws, it.pos.x == 320)
}
",
    ));
}

#[test]
fn a_point_spawns_when_its_cell_enters_the_band() {
    all_pass(&program(
        &[ROW],
        4,
        "test T \"enter\" in Level {
  tick 1
  expect !any(ws, it.pos.x == 176)
  set cx = 8
  tick 1
  expect any(ws, it.pos.x == 176)
  expect any(ws, it.pos.x == 176 && it.pos.y == 0)
}
",
    ));
}

#[test]
fn an_actor_wholly_four_tiles_behind_the_left_edge_is_despawned() {
    // The actor at column 2 spans 16 to 24: gone once 24 <= camera - 32.
    all_pass(&program(
        &[ROW],
        4,
        "test T \"despawn\" in Level {
  set cx = 55
  tick 1
  expect any(ws, it.pos.x == 16)
  set cx = 56
  tick 1
  expect !any(ws, it.pos.x == 16)
}
",
    ));
}

#[test]
fn a_despawned_point_spawns_again_when_the_camera_returns() {
    // Back into the band behind the left edge once 24 > camera - 16.
    all_pass(&program(
        &[ROW],
        4,
        "test T \"return\" in Level {
  set cx = 60
  tick 1
  expect !any(ws, it.pos.x == 16)
  set cx = 40
  tick 1
  expect !any(ws, it.pos.x == 16)
  set cx = 39
  tick 1
  expect any(ws, it.pos.x == 16)
}
",
    ));
}

#[test]
fn an_actor_wholly_four_tiles_past_the_right_edge_is_despawned_and_spawns_again() {
    // Question 728 (2) (a), ruled: the despawn line is on both sides. The
    // actor at column 40 (320..328) is made at camera 145, gone once 320 >=
    // camera + 160 + 32, and made again as its cell re-enters the band.
    all_pass(&program(
        &[ROW],
        4,
        "test T \"right\" in Level {
  set cx = 145
  tick 1
  expect any(ws, it.pos.x == 320)
  set cx = 129
  tick 1
  expect any(ws, it.pos.x == 320)
  set cx = 128
  tick 1
  expect !any(ws, it.pos.x == 320)
  set cx = 145
  tick 1
  expect any(ws, it.pos.x == 320)
}
",
    ));
}

#[test]
fn a_killed_points_actor_never_spawns_again() {
    all_pass(&program(
        &["..w"],
        4,
        "test T \"spent\" in Level {
  tick 1
  set ws[0]?.dead = true
  tick 2
  expect !any(ws, it.pos.x == 16)
  set cx = 200
  tick 1
  set cx = 0
  tick 1
  expect !any(ws, it.pos.x == 16)
}
",
    ));
}

#[test]
fn points_entering_together_spawn_in_legend_order() {
    // Columns 22 and 23 enter at camera 16; reading order is row 0's two,
    // then row 1's.
    let src = program(
        &["......................ww", "......................w"],
        4,
        "test T \"order\" in Level {
  tick 1
  set cx = 16
  tick 1
  expect ws[0]?.pos == (176, 0)
  expect ws[1]?.pos == (184, 0)
  expect ws[2]?.pos == (176, 8)
}
",
    );
    all_pass(&src);
}

#[test]
fn a_full_pool_leaves_the_point_armed_until_its_cell_enters_again() {
    // One slot: column 2 takes it at the start, so column 22 makes nothing
    // at camera 8; freed at camera 56 it is not refilled, column 22 being
    // in the band already; it is once 22 leaves the band (camera 200) and
    // enters it again (199), column 2 staying out of it.
    all_pass(&program(
        &["..w...................w"],
        1,
        "test T \"full\" in Level {
  set cx = 8
  tick 1
  expect ws[0]?.pos.x == 16
  set cx = 56
  tick 1
  expect !any(ws, true)
  set cx = 200
  tick 1
  expect !any(ws, true)
  set cx = 199
  tick 1
  expect ws[0]?.pos.x == 176
}
",
    ));
}

#[test]
fn a_scene_start_makes_a_new_spawn_table() {
    // The point at column 2 is spent by its actor's kill, and spawns again
    // when the scene starts over.
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n{}",
        program(&["..w"], 4, "").replace(
            "var cx: px = 0",
            "var cx: px = 0\nvar n: u8 = 0"
        )
        .replace(
            "  every frame { camera.x = cx }\n  wait 9999",
            "  n += 1\n  wait 3\n  if n == 1 { for w in ws { w.dead = true } }\n  wait 3\n  if n == 1 { goto Level }\n  wait 99"
        )
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(14, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    let alive: Vec<usize> = r.iter().map(|r| r.actors.len()).collect();
    assert_eq!(alive[0], 1, "{alive:?}");
    assert!(alive.contains(&0), "{alive:?}");
    assert_eq!(alive.last(), Some(&1), "{alive:?}");
}

#[test]
fn a_reference_held_across_a_wait_to_a_despawned_actor_is_a_debug_error() {
    // `W` has no `kill` here, and the checker does not yet count a
    // streamed legend's kind as killable (D-REF-ACROSS-WAIT's missed check,
    // ldh-check effects/refwait.rs), so the run must catch the dead
    // reference.
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n{}",
        program(&["..w"], 4, "")
            .replace("  wait until dead\n  kill\n", "  wait 9999\n")
            .replace(
                "var cx: px = 0",
                "var cx: px = 0\nvar seen: i16 = 0\nactor Holder 8x8 sprite s {\n  for w in ws {\n    wait 3\n    seen = w.pos.x as i16\n  }\n  wait 99\n}"
            )
            .replace(
                "  every frame { camera.x = cx }",
                "  spawn Holder\n  every frame { camera.x = cx }\n  wait 1\n  cx = 200"
            )
    );
    let files = parse_clean("t.ldh", &src);
    match run(&files, &input(8, &[])) {
        Err(RunError::Debug {
            check: DebugCheck::DeadActor,
            ..
        }) => {}
        other => panic!("expected a dead-actor debug check, got {other:?}"),
    }
}
