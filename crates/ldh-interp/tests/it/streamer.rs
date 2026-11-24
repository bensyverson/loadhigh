//! The camera streamer's columns and the `edits` log (05 ▸ Camera and
//! streaming, ▸ Maps and their storage; 04 §7 ▸ Logic-readable maps): a
//! map wider than the hardware's 32 columns is kept as a ring, each column
//! the camera's move brings into it written from the map's data patched by
//! its edit log, one one-byte entry a row through the write queue, so
//! every frame the camera shows matches the map (the catch-up schedule is
//! streamer_catchup.rs's); a `settile` on an `edits`
//! map is logged, read back, kept across scene starts, and drawn when its
//! column comes into the ring; a log past its capacity is
//! D-MAP-EDITS-OVERFLOW, a debug error. Spawn points are
//! streamer_spawns.rs's.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
use ldh_interp::{Art, ConvertedImage, DebugCheck, Interp, RunError};

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

/// Map rows of a 64-column map, 17 tall: row r of column c is a wall when
/// bit r of c is set, for r below 6, so no two columns look alike.
fn pattern() -> Vec<Vec<bool>> {
    (0..17)
        .map(|r| (0..64).map(|c: usize| r < 6 && (c >> r) & 1 == 1).collect())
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

/// The pattern map as `map wide … edits N`, then `rest`.
fn program(edits: u16, rest: &str) -> String {
    format!(
        "{HEAD}map wide cell 8 edits {edits} legend {{ '.': empty, '#': wall }} \"\"\"\n{}\n\"\"\"\n{rest}",
        literal(&pattern())
    )
}

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// `ts`: `empty` shade 0, `wall` shade 3.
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

/// Runs `src` for `ticks` ticks, and after each from tick `from` on checks
/// that the screen's 17 map rows show `grid` at the camera. Gives the
/// camera x of each tick.
fn frames_match(src: &str, ticks: u32, from: u32, grid: &[Vec<bool>]) -> Vec<i64> {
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
        let f = interp.frame(&art);
        // Every 4th pixel across, which meets each column shown, at the
        // middle of each tile row.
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

fn error_of(src: &str, ticks: u32) -> RunError {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        if let Err(e) = interp.tick(&[]) {
            return e;
        }
    }
    panic!("ran {ticks} ticks without an error");
}

/// Right at `speed` px a tick for 120 ticks, the map's end at 3 px, then
/// back.
fn scroll(speed: u8) -> String {
    format!(
        "var t: u16 = 0
scene Level {{
  map wide
  every frame {{
    t += 1
    if t <= 120 {{ camera.x += {speed} }} else {{ camera.x -= {speed} }}
  }}
  wait 999
}}
start Level
"
    )
}

#[test]
#[ignore = "pre-release: about 5.8 s alone; every_frame_shows_the_map_at_a_column_a_tick keeps the column streamer warm"]
fn prerelease_every_frame_shows_the_map_scrolling_right_and_back_at_three_px() {
    let cams = frames_match(&program(4, &scroll(3)), 240, 0, &pattern());
    assert!(cams.contains(&352), "reached the map's end: {cams:?}");
    assert_eq!(cams.last(), Some(&0));
}

#[test]
fn every_frame_shows_the_map_at_a_column_a_tick() {
    let cams = frames_match(&program(4, &scroll(8)), 100, 0, &pattern());
    assert!(cams.contains(&352), "{cams:?}");
}

// Two columns a tick tore here until question 729 (b) was ruled: the
// streamer now splits what does not fit over later ticks, and a move too
// fast for the lead is the camera-speed check
// (streamer_catchup.rs ▸ three_columns_a_tick_outruns_the_lead).

/// The tick the camera moves to 48 gains column 32, charged H + 17 × 6 =
/// 110, and the scene's `n` settiles in resident columns 6 each.
fn column_and_settiles(n: u8) -> String {
    let sets: String = (0..n)
        .map(|i| format!("  settile(wide, {i}, 16, ts.wall)\n"))
        .collect();
    program(
        16,
        &format!(
            "scene Level {{\n  map wide\n  wait 2\n  camera.x = 48\n{sets}  wait 99\n}}\nstart Level\n"
        ),
    )
}

#[test]
fn a_column_with_ten_settiles_fits_the_budget() {
    let files = parse_clean("t.ldh", &column_and_settiles(10));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap();
    for t in 0..6 {
        interp
            .tick(&[])
            .unwrap_or_else(|e| panic!("tick {t}: {e:?}"));
    }
}

// Eleven settiles beside the column tore here until question 729 (b):
// the column now takes the room they leave and lands its last row the
// next tick (streamer_catchup.rs ▸
// a_column_beside_eleven_settiles_lands_over_two_ticks_and_never_tears).

#[test]
fn an_edit_off_the_ring_is_drawn_when_its_column_streams_in() {
    // Column 40 is off the ring at the start (0 to 31) and column 3 on it;
    // both edits show whenever the camera shows them, and column 3's again
    // after it has left the ring and come back.
    let mut grid = pattern();
    grid[0][40] = true;
    grid[5][3] = true;
    let src = program(
        4,
        "var t: u16 = 0
scene Level {
  map wide
  settile(wide, 40, 0, ts.wall)
  settile(wide, 3, 5, ts.wall)
  every frame {
    t += 1
    if t <= 120 { camera.x += 3 } else { camera.x -= 3 }
  }
  wait 999
}
start Level
",
    );
    frames_match(&src, 240, 0, &grid);
}

#[test]
fn a_camera_jump_in_a_cut_body_redraws_the_ring() {
    let src = program(
        4,
        "scene Level {\n  map wide\n  wait 2\n  cut { camera.x = 300 }\n  wait 99\n}\nstart Level\n",
    );
    let cams = frames_match(&src, 8, 3, &pattern());
    assert_eq!(cams[7], 300);
}

#[test]
fn a_camera_jump_outside_a_cut_is_the_camera_speed_check() {
    // This was a tear until question 729 (b) was ruled: the streamer no
    // longer queues more than fits, so the move lags, and the screen
    // showing column 37 before it lands is the camera-speed check. One
    // tick's room draws the gained column 32 and ten rows of 33.
    let src = program(
        4,
        "scene Level {\n  map wide\n  wait 2\n  camera.x = 300\n  wait 99\n}\nstart Level\n",
    );
    match error_of(&src, 6) {
        RunError::Debug {
            check:
                DebugCheck::CameraTooFast {
                    axis: ldh_target::stream::Axis::X,
                    line: 37,
                },
            tick: 2,
        } => {}
        e => panic!("expected the camera-speed check at column 37 in tick 2, got {e:?}"),
    }
}

/// `body` in a scene showing the pattern map with an `edits 2` log, and a
/// var `k` that reads a cell's kind back.
fn edits_scene(body: &str) -> String {
    program(
        2,
        &format!(
            "var k: u8 = 9\nscene Level {{\n  map wide\n{body}\n  wait 99\n}}\nscene Other {{\n  wait 1\n  goto Level\n}}\nstart Level\n"
        ),
    )
}

fn var_k(src: &str, ticks: u32) -> i64 {
    let files = parse_clean("t.ldh", src);
    let r = crate::support::run(&files, &crate::support::input(ticks, &[]))
        .unwrap_or_else(|e| panic!("{e:?}"));
    r.last().unwrap().vars["k"]
}

#[test]
fn a_settile_on_an_edits_map_is_read_back() {
    let src = edits_scene(
        "  settile(wide, 40, 0, ts.wall)\n  if tile_at(wide, 40, 0) == ts.wall { k = 1 } else { k = 0 }",
    );
    assert_eq!(var_k(&src, 1), 1);
}

#[test]
fn an_edit_of_a_logged_cell_takes_no_new_entry() {
    let src = edits_scene(
        "  settile(wide, 40, 0, ts.wall)\n  settile(wide, 41, 0, ts.wall)\n  settile(wide, 40, 0, ts.empty)\n  if tile_at(wide, 40, 0) == ts.wall { k = 1 } else { k = 0 }",
    );
    assert_eq!(var_k(&src, 1), 0);
}

#[test]
fn an_edit_past_the_logs_capacity_is_a_debug_error() {
    let src = edits_scene(
        "  settile(wide, 40, 0, ts.wall)\n  settile(wide, 41, 0, ts.wall)\n  settile(wide, 42, 0, ts.wall)",
    );
    match error_of(&src, 2) {
        RunError::Debug {
            check: DebugCheck::MapEditsOverflow { ref map, capacity },
            tick: 0,
        } => {
            assert_eq!((&**map, capacity), ("wide", 2));
            let e = error_of(&src, 2).to_string();
            assert!(e.contains("map wide recorded 3 edits; capacity 2"), "{e}");
        }
        e => panic!("expected D-MAP-EDITS-OVERFLOW, got {e:?}"),
    }
}

#[test]
fn the_edit_log_outlives_its_scene() {
    // 04 §7 ▸ A scene resets itself: a game that wants a level to remember
    // its edits across entries keeps them in `edits N`.
    let src = program(
        2,
        "var k: u8 = 9
var n: u8 = 0
scene Level {
  map wide
  n += 1
  if n == 1 { settile(wide, 40, 0, ts.wall) }
  if tile_at(wide, 40, 0) == ts.wall { k = 1 } else { k = 0 }
  wait 1
  if n == 1 { goto Level }
  wait 99
}
start Level
",
    );
    let files = parse_clean("t.ldh", &src);
    let r = crate::support::run(&files, &crate::support::input(4, &[])).unwrap();
    let last = r.last().unwrap();
    assert_eq!((last.vars["n"], last.vars["k"]), (2, 1));
}
