//! The camera streamer on both axes (question 728, rulings ▸ Ninety-ninth
//! round 1): a map taller than the hardware map is a ring of rows as a
//! wider one is of columns, each row a run of consecutive bytes wrapping
//! at the hardware row; the activation band and the despawn line lie on
//! every axis the map scrolls, on both sides.

use ldh_interp::TestOutcome;

use crate::stream_view::{HEAD, frames_match, map_decl, pattern};
use crate::waits::outcomes;

/// A scene showing map `m`, declared by `map`, moving the camera by (`dx`, `dy`) a tick for
/// `half` ticks, then back.
fn mover(map: &str, dx: u8, dy: u8, half: u32) -> String {
    format!(
        "{HEAD}{map}var t: u16 = 0
scene Level {{
  map m
  every frame {{
    t += 1
    if t <= {half} {{ camera.x += {dx}; camera.y += {dy} }} else {{ camera.x -= {dx}; camera.y -= {dy} }}
  }}
  wait 9999
}}
start Level
"
    )
}

#[test]
#[ignore = "pre-release: about 5 s alone; a_64_row_map_streams_down_and_back_a_row_a_tick keeps the row streamer warm"]
fn prerelease_a_64_row_map_streams_down_and_back_at_three_px_a_tick() {
    let g = pattern(20, 64);
    let src = mover(&map_decl("m", "", &g), 0, 3, 123);
    let cams = frames_match(&src, 246, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(0, 368)), "reached the map's bottom");
    assert_eq!(cams.last(), Some(&(0, 0)));
}

#[test]
fn a_64_row_map_streams_down_and_back_a_row_a_tick() {
    let g = pattern(20, 64);
    let src = mover(&map_decl("m", "", &g), 0, 8, 46);
    let cams = frames_match(&src, 92, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(0, 368)));
}

#[test]
#[ignore = "pre-release: about 4.7 s alone; ldh-oracle's streamer::a_map_wide_and_tall_streams_both_axes_as_the_interpreter keeps both axes warm"]
fn prerelease_a_64_by_64_map_streams_diagonally_and_back() {
    // Each row of a map wider than the hardware map is two runs where the
    // ring wraps; a diagonal move gains a column and a row in a tick.
    let g = pattern(64, 64);
    let src = mover(&map_decl("m", "", &g), 5, 5, 74);
    let cams = frames_match(&src, 148, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(352, 368)), "{:?}", &cams[65..80]);
    assert_eq!(cams.last(), Some(&(0, 0)));
}

#[test]
fn an_edit_off_the_ring_below_is_drawn_when_its_row_streams_in() {
    let mut g = pattern(40, 64);
    g[50][5] = !g[50][5];
    g[2][36] = !g[2][36];
    let tile = |w: bool| if w { "wall" } else { "empty" };
    let map = map_decl("m", "edits 4", &pattern(40, 64));
    let src = format!(
        "{HEAD}{map}var t: u16 = 0
scene Level {{
  map m
  settile(m, 5, 50, ts.{})
  settile(m, 36, 2, ts.{})
  every frame {{
    t += 1
    if t <= 62 {{ camera.y += 6 }} else if t <= 124 {{ camera.y -= 6 }} else {{ camera.x += 8 }}
  }}
  wait 9999
}}
start Level
",
        tile(g[50][5]),
        tile(g[2][36])
    );
    // Down past row 50 and back, then right past column 36: each edit is
    // off its axis's ring at the start and shown once its line streams in.
    let cams = frames_match(&src, 145, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(0, 368)) && cams.contains(&(160, 0)));
}

/// A 20 × 64 map (a spawn point `w` at each cell given) whose scene sets
/// the camera to (0, `cy`) every tick.
fn tall(points: &[(usize, usize)], rest: &str) -> String {
    let rows: Vec<String> = (0..64)
        .map(|r| {
            (0..20)
                .map(|c| if points.contains(&(c, r)) { 'w' } else { '.' })
                .collect()
        })
        .collect();
    format!(
        "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {{
  wait 9999
}}
pool ws: W[4]
map tall cell 8 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
var cy: px = 0
scene Level {{
  map tall
  every frame {{ camera.y = cy }}
  wait 9999
}}
start Level
{rest}",
        rows.join("\n")
    )
}

fn all_pass(src: &str) {
    for (name, outcome) in outcomes(src) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

#[test]
fn a_taller_maps_points_spawn_as_their_rows_enter_the_band_below() {
    // Row 19 spans 152..160, the band's bottom 144 + 16 at camera 0; row 20
    // enters at camera 1.
    all_pass(&tall(
        &[(3, 19), (4, 20)],
        "test T \"below\" in Level {
  expect any(ws, it.pos == (24, 152))
  expect !any(ws, it.pos.y == 160)
  set cy = 1
  tick 1
  expect any(ws, it.pos == (32, 160))
}
",
    ));
}

#[test]
fn a_taller_maps_actor_is_despawned_4_tiles_above_and_below() {
    // Row 2's actor (16..24) is gone once 24 <= camera − 32; row 40's
    // (320..328) is made once 320 < camera + 144 + 16, at 161, and gone
    // again back at 144, its top at 320 >= 144 + 144 + 32. The camera
    // moves within the ring's lead below, eight rows.
    all_pass(&tall(
        &[(1, 2), (1, 40)],
        "test T \"despawn\" in Level {
  set cy = 55
  tick 1
  expect any(ws, it.pos.y == 16)
  set cy = 56
  tick 1
  expect !any(ws, it.pos.y == 16)
  set cy = 100
  tick 3
  set cy = 160
  tick 1
  expect !any(ws, it.pos.y == 320)
  set cy = 161
  tick 1
  expect any(ws, it.pos.y == 320)
  set cy = 145
  tick 1
  expect any(ws, it.pos.y == 320)
  set cy = 144
  tick 1
  expect !any(ws, it.pos.y == 320)
}
",
    ));
}
