//! Review rv142's probes of the camera streamer (commit 4f228803): the
//! ring at a map's ends, a `settile` racing a column's write, a jump in a
//! cut, a scene change mid-scroll, spawn points against kills, recycling
//! and reused slots, and a `settile` on a map the scene does not show.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
use ldh_interp::{Art, ConvertedImage, DebugCheck, Interp, RunError, TestOutcome};

use crate::support::{check, parse_clean};
use crate::waits::outcomes;

const HEAD: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

/// `cols` columns, 17 rows: row r of column c is a wall when bit r of c
/// is set, for r below 6 (streamer.rs's pattern, any width).
fn pattern(cols: usize) -> Vec<Vec<bool>> {
    (0..17)
        .map(|r| {
            (0..cols)
                .map(|c: usize| r < 6 && (c >> r) & 1 == 1)
                .collect()
        })
        .collect()
}

fn inverted(cols: usize) -> Vec<Vec<bool>> {
    pattern(cols)
        .into_iter()
        .map(|row| row.into_iter().map(|w| !w).collect())
        .collect()
}

fn literal(grid: &[Vec<bool>]) -> String {
    grid.iter()
        .map(|row| {
            row.iter()
                .map(|&w| if w { '#' } else { '.' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn map_decl(name: &str, storage: &str, grid: &[Vec<bool>]) -> String {
    format!(
        "map {name} cell 8 {storage} legend {{ '.': empty, '#': wall }} \"\"\"\n{}\n\"\"\"\n",
        literal(grid)
    )
}

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

fn art() -> Art {
    let entry = |index| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    let asset = ImageAsset {
        kind: ImageKind::Tiles,
        source: "assets/tiles/ts.png".to_owned(),
        label: "ts".to_owned(),
        width: 2,
        height: 1,
        tiles: 2,
        frames: None,
        objects: None,
        object_size: None,
        obp: None,
        preview: String::new(),
        tile_map: vec![entry(0), entry(1)],
        gbc: None,
    };
    let ts = ConvertedImage {
        asset,
        data: [solid(0), solid(3)].concat(),
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("ts".to_owned(), ts)]),
        fonts: BTreeMap::new(),
    }
}

/// Runs `src` for `ticks` ticks and, from tick `from` on, checks the
/// screen's 17 map rows against the grid `want(tick)` gives (None: skip
/// the tick). Gives each tick's camera x.
fn frames_match(
    src: &str,
    ticks: u32,
    from: u32,
    want: &dyn Fn(u32) -> Option<Vec<Vec<bool>>>,
) -> Vec<i64> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let art = art();
    let mut cams = Vec::new();
    for t in 0..ticks {
        interp
            .tick(&[])
            .unwrap_or_else(|e| panic!("tick {t}: {e:?}"));
        let cam = interp.record().camera.x >> 8;
        cams.push(cam);
        if t < from {
            continue;
        }
        let Some(grid) = want(t) else { continue };
        let f = interp.frame(&art);
        for y in (4..136u16).step_by(8) {
            for x in (0..160u16).step_by(4) {
                let mx = (cam + i64::from(x)) as usize / 8;
                let want = if grid[usize::from(y / 8)][mx] { 3 } else { 0 };
                assert_eq!(
                    f.shade(x, y),
                    want,
                    "tick {t}, camera {cam}: pixel ({x}, {y}), map column {mx}"
                );
            }
        }
    }
    cams
}

fn error_of(src: &str, ticks: u32) -> Option<RunError> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        if let Err(e) = interp.tick(&[]) {
            return Some(e);
        }
    }
    None
}

// ---- the ring at the map's ends ----

/// A map of `cols` columns scrolled right at `speed` px a tick for
/// `ticks / 2` ticks, then back.
fn scroll(cols: usize, speed: u8, half: u32) -> String {
    format!(
        "{HEAD}{}var t: u16 = 0
scene Level {{
  map wide
  every frame {{
    t += 1
    if t <= {half} {{ camera.x += {speed} }} else {{ camera.x -= {speed} }}
  }}
  wait 9999
}}
start Level
",
        map_decl("wide", "", &pattern(cols))
    )
}

#[test]
fn a_33_column_map_streams_right_and_back_a_pixel_a_tick() {
    let g = pattern(33);
    let cams = frames_match(&scroll(33, 1, 110), 225, 0, &|_| Some(g.clone()));
    assert!(cams.contains(&104), "{cams:?}");
    assert_eq!(cams.last(), Some(&0));
}

#[test]
fn a_33_column_map_streams_right_and_back_a_column_a_tick() {
    let g = pattern(33);
    let cams = frames_match(&scroll(33, 8, 16), 34, 0, &|_| Some(g.clone()));
    assert!(cams.contains(&104), "{cams:?}");
    assert_eq!(cams.last(), Some(&0));
}

#[test]
fn a_40_column_map_streams_at_seven_px_a_tick() {
    // Seven pixels never gains two columns in a tick; the camera's
    // floor-to-tile steps cross the ring's clamp at both ends.
    let g = pattern(40);
    let cams = frames_match(&scroll(40, 7, 30), 60, 0, &|_| Some(g.clone()));
    assert!(cams.contains(&160), "{cams:?}");
}

// ---- settile against the ring ----

/// A 64-column `edits 8` map; the scene runs `body` then scrolls right
/// 8 px a tick to 400, then back to 0.
fn edit_scroll(body: &str) -> String {
    format!(
        "{HEAD}{}var t: u16 = 0
var go: bool = false
scene Level {{
  map wide
  every frame {{
    if go {{
      t += 1
      if t <= 50 {{ camera.x += 8 }} else {{ camera.x -= 8 }}
    }}
  }}
{body}
  go = true
  wait 9999
}}
start Level
",
        map_decl("wide", "edits 8", &pattern(64))
    )
}

#[test]
fn a_settile_in_the_tick_its_column_streams_in_shows() {
    // Tick 2's jump to 48 gains column 32 into hardware column 0. Column 32
    // is edited that tick (off the old ring), and column 0, which leaves
    // the ring that tick into the hardware column column 32 takes.
    let src = edit_scroll(
        "  wait 2\n  camera.x = 48\n  settile(wide, 32, 1, ts.wall)\n  settile(wide, 0, 1, ts.wall)\n  settile(wide, 0, 2, ts.wall)\n",
    );
    let mut g = pattern(64);
    g[1][32] = true;
    g[1][0] = true;
    g[2][0] = true;
    let cams = frames_match(&src, 110, 0, &|t| {
        if t < 2 {
            Some(pattern(64))
        } else {
            Some(g.clone())
        }
    });
    assert_eq!(cams.last(), Some(&0));
}

#[test]
fn a_settile_before_the_camera_move_in_the_same_tick_shows() {
    let src = edit_scroll(
        "  wait 2\n  settile(wide, 32, 1, ts.wall)\n  settile(wide, 0, 1, ts.wall)\n  camera.x = 48\n",
    );
    let mut g = pattern(64);
    g[1][32] = true;
    g[1][0] = true;
    frames_match(&src, 110, 2, &|_| Some(g.clone()));
}

#[test]
fn a_settile_after_a_jump_in_a_cut_body_shows_on_both_sides() {
    // In the cut the ring moves from 0..31 to 32..63 only after the body:
    // column 3's edit is queued at hardware column 3, which column 35 then
    // takes; column 45's is not queued, and the body's columns draw it.
    let src = edit_scroll(
        "  wait 2\n  cut {\n    camera.x = 300\n    settile(wide, 3, 1, ts.wall)\n    settile(wide, 45, 1, ts.wall)\n  }\n  camera.x = 0\n  cut { camera.x = 0 }\n",
    );
    let mut g = pattern(64);
    g[1][3] = true;
    g[1][45] = true;
    frames_match(&src, 110, 4, &|_| Some(g.clone()));
}

#[test]
fn a_settile_off_the_ring_at_the_maps_right_end_is_drawn_coming_back() {
    let src = edit_scroll(
        "  cut { camera.x = 352 }\n  settile(wide, 0, 1, ts.wall)\n  settile(wide, 31, 1, ts.wall)\n  settile(wide, 32, 1, ts.wall)\n  wait 1\n  cut { camera.x = 0 }\n  wait 1\n  cut { camera.x = 352 }\n",
    );
    let mut g = pattern(64);
    g[1][0] = true;
    g[1][31] = true;
    g[1][32] = true;
    frames_match(&src, 110, 3, &|_| Some(g.clone()));
}

// ---- scene changes ----

#[test]
fn an_edit_off_the_ring_survives_a_restart_and_streams_in() {
    // Column 40 is edited while the camera is at 0 (off the ring), the
    // scene restarts, and the edit shows when the column streams in.
    let src = format!(
        "{HEAD}{}var n: u8 = 0
var t: u16 = 0
scene Level {{
  map wide
  n += 1
  if n == 1 {{
    settile(wide, 40, 1, ts.wall)
    settile(wide, 2, 1, ts.wall)
    wait 1
    goto Level
  }}
  every frame {{ t += 1; if t <= 40 {{ camera.x += 8 }} }}
  wait 9999
}}
start Level
",
        map_decl("wide", "edits 4", &pattern(64))
    );
    let mut g = pattern(64);
    g[1][40] = true;
    g[1][2] = true;
    frames_match(&src, 45, 0, &|_| Some(g.clone()));
}

#[test]
fn a_goto_in_a_scrolling_tick_draws_the_next_maps_ring() {
    // Level scrolls `a` right 8 px a tick; at 200 it moves once more and
    // goes to Next, which shows `b`, the inverse, and scrolls it.
    let src = format!(
        "{HEAD}{}{}var t: u16 = 0
scene Level {{
  map a
  every frame {{
    camera.x += 8
    if camera.x >= 200 {{ goto Next }}
  }}
  wait 9999
}}
scene Next {{
  map b
  every frame {{ t += 1; if t <= 30 {{ camera.x += 8 }} else {{ camera.x -= 8 }} }}
  wait 9999
}}
start Level
",
        map_decl("a", "", &pattern(64)),
        map_decl("b", "", &inverted(64))
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap();
    let art = art();
    let (a, b) = (pattern(64), inverted(64));
    let mut in_b = false;
    for t in 0..90 {
        interp
            .tick(&[])
            .unwrap_or_else(|e| panic!("tick {t}: {e:?}"));
        let cam = interp.record().camera.x >> 8;
        // The goto's tick shows `a` at 200, the start shows `b` at 0.
        if cam == 0 && t > 5 {
            in_b = true;
        }
        let grid = if in_b { &b } else { &a };
        let f = interp.frame(&art);
        for y in (4..136u16).step_by(8) {
            for x in (0..160u16).step_by(4) {
                let mx = (cam + i64::from(x)) as usize / 8;
                let want = if grid[usize::from(y / 8)][mx] { 3 } else { 0 };
                assert_eq!(
                    f.shade(x, y),
                    want,
                    "tick {t}, camera {cam}, in b {in_b}: ({x}, {y})"
                );
            }
        }
    }
    assert!(in_b);
}

// ---- spawn points ----

/// streamer_spawns.rs's program with a `kill` the scene can trigger: the
/// scene sets the camera to `cx` every tick and, when `zap` is set, kills
/// every member of `ws` in the same tick.
fn spawns(rows: &[&str], pool: &str, rest: &str) -> String {
    let grid: Vec<String> = rows.iter().map(|r| format!("{r:.<64}")).collect();
    format!(
        "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {{
  wait 9999
}}
pool ws: {pool}
map wide cell 8 edits 1 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
var cx: px = 0
var zap: bool = false
scene Level {{
  map wide
  every frame {{
    camera.x = cx
    if zap {{
      for w in ws {{ kill w }}
      zap = false
    }}
  }}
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

#[test]
fn a_game_kill_in_the_despawning_tick_spends_the_point() {
    // Camera 56 puts the column-2 actor 4 tiles behind; the same tick the
    // game kills it. The kill wins: the point is spent.
    all_pass(&spawns(
        &["..w"],
        "W[4]",
        "test T \"kill and despawn\" in Level {
  tick 1
  expect any(ws, it.pos.x == 16)
  set zap = true
  set cx = 56
  tick 1
  expect !any(ws, true)
  set cx = 0
  tick 2
  expect !any(ws, true)
}
",
    ));
}

#[test]
fn a_spent_points_slot_reused_by_another_point_keeps_both_states() {
    // Two slots. Column 2's actor (slot 0) is killed: spent. Column 30's
    // spawns into slot 0 at camera 80, is despawned at 300 (armed), spawns
    // again as its cell re-enters at 150; at 0 column 2 enters with a slot
    // free and must not spawn, and column 30's actor, 4 tiles past the
    // right edge, is despawned (question 728, ruled after this probe was
    // written: it expected the actor to stay), to spawn again at 80.
    // (Moves stay within the write budget.)
    all_pass(&spawns(
        &["..w...........................w"],
        "W[2]",
        "test T \"reuse\" in Level {
  tick 1
  set zap = true
  tick 1
  expect !any(ws, true)
  set cx = 80
  tick 1
  expect ws[0]?.pos.x == 240
  set cx = 200
  tick 1
  set cx = 300
  tick 1
  expect !any(ws, true)
  set cx = 150
  tick 1
  expect ws[0]?.pos.x == 240
  set cx = 0
  tick 1
  expect !any(ws, it.pos.x == 16)
  expect !any(ws, true)
  set cx = 80
  tick 1
  expect ws[0]?.pos.x == 240
}
",
    ));
}

#[test]
fn a_point_a_recycling_spawn_replaced_spawns_when_it_enters_again() {
    // `ws` recycles one slot: column 22 entering at camera 8 replaces
    // column 2's actor, whose cell stays in the band; once it leaves (60)
    // and enters again (0) it spawns, replacing column 22's.
    all_pass(&spawns(
        &["..w...................w"],
        "W[1] recycle",
        "test T \"recycled\" in Level {
  tick 1
  expect ws[0]?.pos.x == 16
  set cx = 8
  tick 1
  expect ws[0]?.pos.x == 176
  set cx = 60
  tick 1
  expect ws[0]?.pos.x == 176
  set cx = 0
  tick 1
  expect ws[0]?.pos.x == 16
  set cx = 8
  tick 1
  expect ws[0]?.pos.x == 176
}
",
    ));
}

#[test]
fn a_point_at_the_33_column_maps_last_column_spawns_at_the_band_edge() {
    // Column 32 spans 256 to 264; the band reaches camera + 176.
    let src = "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {
  wait 9999
}
pool ws: W[2]
map wide cell 8 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
................................w
.................................
\"\"\"
var cx: px = 0
scene Level {
  map wide
  every frame { camera.x = cx }
  wait 9999
}
start Level
test T \"edge\" in Level {
  set cx = 80
  tick 1
  expect !any(ws, true)
  set cx = 81
  tick 1
  expect ws[0]?.pos.x == 256
  set cx = 104
  tick 1
  expect ws[0]?.pos.x == 256
}
";
    all_pass(src);
}

// ---- tearing ----

/// The camera-speed check's tick and column, or a panic naming what
/// stopped the run instead.
fn camera_too_fast(e: Option<RunError>) -> (u32, u16) {
    match e {
        Some(RunError::Debug {
            check:
                DebugCheck::CameraTooFast {
                    axis: ldh_target::stream::Axis::X,
                    line,
                },
            tick,
        }) => (tick, line),
        e => panic!("expected the camera-speed check, got {e:?}"),
    }
}

#[test]
fn a_camera_jump_inside_allow_tear_is_the_camera_speed_check() {
    // rv142 F3 asked that this not stop the run, when the jump tore. Under
    // question 729 (b) nothing tears: the gained columns lag, and the
    // screen showing column 37 before it lands is the camera-speed check,
    // which is not a tear, so `allow tear` does not excuse it (the
    // ruling names no exemption).
    let src = format!(
        "{HEAD}{}scene Level {{\n  map wide\n  wait 2\n  allow tear {{ camera.x = 300 }}\n  wait 99\n}}\nstart Level\n",
        map_decl("wide", "", &pattern(64))
    );
    assert_eq!(camera_too_fast(error_of(&src, 6)), (2, 37));
}

#[test]
fn a_leftward_jump_past_the_lead_is_the_camera_speed_check() {
    // This tore until question 729 (b). From 300 (ring 32..63) to 200 the
    // ring gains 31 down to 20, nearest the screen first; one tick's room
    // draws 31 and ten rows of 30, and the screen shows 25 to 45.
    let src = format!(
        "{HEAD}{}scene Level {{\n  map wide\n  cut {{ camera.x = 300 }}\n  wait 2\n  camera.x = 200\n  wait 99\n}}\nstart Level\n",
        map_decl("wide", "", &pattern(64))
    );
    assert_eq!(camera_too_fast(error_of(&src, 8)), (3, 30));
}

// ---- a settile on a map the scene does not show (question 80 (3)) ----

/// Scene Level shows `shown`, a 20-column ROM map of empty cells, and
/// settiles cell (3, 1) of `other`, a 20-column map stored as `storage`.
fn unshown(storage: &str) -> String {
    let empty = vec![vec![false; 20]; 17];
    format!(
        "{HEAD}{}{}scene Level {{\n  map shown\n  wait 1\n  settile(other, 3, 1, ts.wall)\n  wait 99\n}}\nstart Level\n",
        map_decl("shown", "", &empty),
        map_decl("other", storage, &empty)
    )
}

#[test]
fn a_settile_on_an_unshown_edits_map_queues_nothing() {
    let empty = vec![vec![false; 20]; 17];
    frames_match(&unshown("edits 4"), 4, 0, &|_| Some(empty.clone()));
}

#[test]
fn a_settile_on_an_unshown_ram_map_queues_nothing() {
    let empty = vec![vec![false; 20]; 17];
    frames_match(&unshown("ram"), 4, 0, &|_| Some(empty.clone()));
}

// ---- a despawn is a kill ----

#[test]
fn a_despawn_runs_finally_beside_a_game_kill_in_the_same_tick() {
    // Column 2's actor is despawned at camera 56 while column 10's is
    // killed by the game in the same tick: both `finally` bodies run.
    let src = "sprite s 8x8 (a)
tiles ts (empty)
var fin: u8 = 0
actor W 8x8 sprite s {
  race { wait 9999 } with { wait 9999 } finally { fin += 1 }
}
pool ws: W[4]
map wide cell 8 edits 1 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
..w.......w.....................................................
\"\"\"
var cx: px = 0
scene Level {
  map wide
  every frame {
    camera.x = cx
    if cx == 56 { for w in ws { if w.pos.x == 80 { kill w } } }
  }
  wait 9999
}
start Level
test T \"fin\" in Level {
  tick 1
  expect fin == 0
  set cx = 56
  tick 1
  expect fin == 2
  expect !any(ws, true)
}
";
    all_pass(src);
}

// ---- the log and tests ----

#[test]
fn one_tests_edits_do_not_reach_the_next_test() {
    let src = format!(
        "tiles ts (empty, wall)\n{}var k: u8 = 0
var doit: bool = false
scene Level {{
  map wide
  every frame {{
    if doit {{ settile(wide, 40, 1, ts.wall) }}
    if tile_at(wide, 40, 1) == ts.wall {{ k = 1 }} else {{ k = 0 }}
  }}
  wait 9999
}}
start Level
test A \"edits\" in Level {{
  set doit = true
  tick 1
  expect k == 1
}}
test B \"fresh\" in Level {{
  tick 1
  expect k == 0
}}
",
        map_decl("wide", "edits 4", &pattern(64))
    );
    all_pass(&src);
}
