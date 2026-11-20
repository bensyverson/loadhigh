//! A scene's map, the tile built-ins and phase 6's animation step (leaf
//! JOXGM2), each on a small program: legend spawns at a cell's top-left
//! pixel, in reading order and live in the first tick (04 §7 ▸ A scene
//! resets itself); `props_at`'s edges and `tile_at`'s precondition (05 ▸
//! std.platformer); `settile` on a `ram` map's shadow, reloaded by a scene
//! start; and an animation's restart, no-op and freeze (04 §7 ▸ Animation,
//! as ruled), with `anim` traced as S7's first frame + 1. Written after
//! the code the plat probes drove (plat_lines.rs), so each was green on its
//! first run.

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run, run_shaped};

const ASSETS: &str = "game G { target: dmg, edition: 1 }
sprite hero 8x8 (idle, a1, a2, b1) {
  go: [a1, a2] every 2
  other: [b1, idle] every 2
}
tiles ts (empty, wall, coin)
tileprops ts { solid: [wall], pickup: [coin] }
";

/// A map whose legend spawns `Hero`, alone and into `heroes`.
const MAP: &str = "map level cell 8 ram legend { '.': empty, '#': wall, 'o': coin, '@': empty spawn Hero, 'w': empty spawn Hero in heroes } \"\"\"
#w..
#.o@
\"\"\"
";

/// A `Hero` that waits, its pool, and the map.
fn with_map() -> String {
    format!("{ASSETS}actor Hero 8x8 sprite hero {{\n  wait 99\n}}\npool heroes: Hero[2]\n{MAP}")
}

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap()
}

fn field(r: &TraceRecord, actor: usize, f: &str) -> i64 {
    r.actors[actor].fields[f]
}

#[test]
fn legend_spawns_stand_at_their_cells_in_reading_order_and_run_at_once() {
    let src = format!(
        "{ASSETS}{MAP}var turns: u8 = 0\nactor Hero 8x8 sprite hero {{\n  every frame {{ turns += 1 }}\n}}\npool heroes: Hero[2]\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    );
    let r = records(&src, 1);
    // Row 0's `w` (column 1), then row 1's `@` (column 3).
    assert_eq!(r[0].actors.len(), 2);
    assert_eq!(
        (field(&r[0], 0, "pos.x"), field(&r[0], 0, "pos.y")),
        (8 << 8, 0)
    );
    assert_eq!(
        (field(&r[0], 1, "pos.x"), field(&r[0], 1, "pos.y")),
        (24 << 8, 8 << 8)
    );
    assert_eq!(r[0].actors[0].kind, "Hero");
    // Both ran in the scene's first tick.
    assert_eq!(r[0].vars["turns"], 2);
}

#[test]
fn props_at_reads_a_cells_properties_and_the_maps_edges() {
    let base = with_map();
    let src = format!(
        "{base}var a: bool = false\nvar b: bool = false\nvar c: bool = false\nvar d: bool = false\nscene Level {{\n  map level\n  a = props_at(level, 0, 0).solid\n  b = props_at(level, 2, 1).pickup\n  c = props_at(level, -1, 5).solid\n  d = props_at(level, 1, 7).solid\n  wait 9\n}}\nstart Level\n"
    );
    let r = records(&src, 1);
    // A wall; a coin; a column outside the map is solid; a row outside it
    // has no properties.
    assert_eq!(
        [
            r[0].vars["a"],
            r[0].vars["b"],
            r[0].vars["c"],
            r[0].vars["d"]
        ],
        [1, 1, 1, 0]
    );
}

#[test]
fn tile_at_outside_the_map_stops() {
    let base = with_map();
    let src = format!(
        "{base}var k: ts.Tile = ts.empty\nscene Level {{\n  map level\n  k = tile_at(level, 0, 2)\n  wait 9\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    let e = run(&files, &input(1, &[])).unwrap_err();
    assert!(
        matches!(
            e,
            RunError::Debug {
                check: DebugCheck::Bounds { index: 2, len: 2 },
                ..
            }
        ),
        "{e:?}"
    );
}

#[test]
fn settile_writes_the_shadow_and_a_scene_start_reloads_it() {
    let base = with_map();
    let src = format!(
        "{base}var seen: ts.Tile = ts.empty\nvar n: u8 = 0\nscene Level {{\n  map level\n  n += 1\n  seen = tile_at(level, 2, 1)\n  if n == 1 {{\n    settile(level, 2, 1, ts.empty)\n    seen = tile_at(level, 2, 1)\n    wait 1\n    goto Level\n  }}\n  wait 9\n}}\nstart Level\n"
    );
    let r = records(&src, 3);
    // The coin is gone after the settile, and back after the scene starts
    // again (`seen` is the coin's kind, 2, then empty, 0, then 2).
    assert_eq!(r[0].vars["seen"], 0);
    assert_eq!(r[2].vars["seen"], 2);
}

#[test]
fn a_cells_traced_value_and_its_settile_are_in_the_record() {
    let base = with_map();
    let src = format!(
        "{base}scene Level {{\n  map level\n  settile(level, 2, 1, ts.wall)\n  wait 9\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    let shape = TraceShape {
        cells: vec![("level".into(), 1, 2), ("level".into(), 0, 0)],
        display: true,
        stream: false,
        arrays: false,
        lines: true,
    };
    let r = run_shaped(&files, &input(1, &[]), shape).unwrap();
    let maps = r[0].maps.as_ref().unwrap();
    assert_eq!(maps["level"]["r1c2"], 1);
    assert_eq!(maps["level"]["r0c0"], 1);
    let wrote = r[0].wrote.as_ref().unwrap();
    assert_eq!(wrote[0].path, "maps.level.r1c2");
    assert_eq!(wrote[0].statement, "@L18");
    // One entry of one byte drains within the tick.
    assert_eq!(r[0].display.unwrap().backlog.visible, 0);
}

#[test]
fn texts_past_the_budget_wait_in_the_backlog_and_a_split_group_tears() {
    // Each `text` of 60 glyphs is an entry of 65 against B = 170, behind a
    // header of 8: two fit (138), the third waits, and the drain stopped
    // inside the group, a tear (04 §7). Written in the scene's second tick:
    // its first runs with the display off, unbudgeted (04 §7 ▸ Scene start;
    // leaf qNbiK8), and in a scene that allows tear, since a tear outside
    // `allow tear` is a debug error (view.rs).
    let long = "x".repeat(60);
    let src = format!(
        "{ASSETS}scene Level allow tear {{\n  wait 1\n  text \"{long}\" at (0, 0)\n  text \"{long}\" at (0, 1)\n  text \"{long}\" at (0, 2)\n  wait 9\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    let r = run_shaped(&files, &input(3, &[]), shape).unwrap();
    let d = r[1].display.unwrap();
    assert_eq!((d.backlog.visible, d.tear), (65, 1));
    assert_eq!(r[2].display.unwrap().backlog.visible, 0);
}

/// The hero's frame and traced `anim` after each tick, with `body` its
/// script.
fn frames(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<(i64, i64)> {
    let src = format!(
        "{ASSETS}actor Hero 8x8 sprite hero {{\n{body}\n}}\npool heroes: Hero[2]\nscene Level {{\n  spawn Hero\n  wait 99\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks + 1, keys))
        .unwrap()
        .iter()
        .skip(1)
        .map(|r| (field(r, 0, "frame"), field(r, 0, "anim")))
        .collect()
}

#[test]
fn an_animation_steps_its_frames_and_is_traced_as_its_first_frame_plus_one() {
    // `go` is a1 (1), a2 (2) every 2: the counter steps before the frame is
    // chosen (S7's DrawActor16), so a1 shows one tick, then a2 two.
    let f = frames("  anim go\n  wait 99", 5, &[]);
    assert_eq!(f, [(1, 2), (2, 2), (2, 2), (1, 2), (1, 2)]);
}

#[test]
fn a_different_animation_restarts_its_cycle_and_the_same_one_is_a_no_op() {
    // At tick 3 `other` (b1 = 3, idle = 0) replaces `go`, from its first
    // frame; `go` assigned again while playing changes nothing.
    let body = "  anim go\n  wait 1\n  anim go\n  wait 1\n  anim other\n  wait 99";
    let f = frames(body, 5, &[]);
    assert_eq!(f, [(1, 2), (2, 2), (3, 4), (0, 4), (0, 4)]);
}

#[test]
fn a_frozen_actor_stops_animating() {
    let src = format!(
        "{ASSETS}actor Hero 8x8 sprite hero {{\n  anim go\n  wait 99\n}}\nscene Level {{\n  spawn Hero\n  wait 1\n  wait 1\n  suspend others {{\n    wait 4\n  }}\n  wait 99\n}}\nstart Level\n"
    );
    let r = records(&src, 7);
    let f: Vec<i64> = r.iter().skip(1).map(|r| field(r, 0, "frame")).collect();
    // Frozen for ticks 2 to 5: the frame holds at a1 (1).
    assert_eq!(f, [1, 1, 1, 1, 1, 2]);
}

#[test]
fn a_cycle_that_does_not_divide_256_keeps_its_phase() {
    // Three frames every 3 ticks is a 9-tick cycle. The counter wraps at the
    // cycle's length (04 §7 ▸ Animation), not at S7's 256, so tick 256 is
    // 256 % 9 = 4 into the cycle, not 0: run past the 256th tick.
    let src = "game G { target: dmg, edition: 1 }
sprite spin 8x8 (idle, a, b, c) {
  turn: [a, b, c] every 3
}
actor Hero 8x8 sprite spin {
  anim turn
  wait 999
}
pool heroes: Hero[2]
scene Level {
  spawn Hero
  wait 999
}
start Level
";
    let files = parse_clean("t.ldh", src);
    let rows = run(&files, &input(401, &[])).unwrap();
    for (i, r) in rows.iter().enumerate().skip(1) {
        // The first tick's counter step is the cycle's tick 1.
        let t = i % 9;
        assert_eq!(field(r, 0, "frame"), [1, 2, 3][t / 3], "tick {i}");
    }
}
