//! The camera streamer draws a `ram` map's columns and rows from its
//! shadow (question 80 (4); 04 §7 ▸ What a map write does; leaf MbIu2X): a
//! generated floor may be larger than the hardware map, held in the 32 by
//! 32 ring as an authored one is. A cell the program has written is drawn
//! as the shadow holds it when its line comes in, whether it was written
//! inside the ring (queued at its ring cell), or outside it (the shadow
//! alone). Every frame the camera shows is checked against the map as the
//! program has left it.

use ldh_interp::TestOutcome;

use crate::stream_view::{Grid, HEAD, frames_match, map_decl, pattern};
use crate::waits::outcomes;

/// A scene showing `m` moving the camera by (`dx`, `dy`) a tick for `half`
/// ticks, then back.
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
fn a_64_column_ram_map_streams_right_and_back_from_its_shadow() {
    let g = pattern(64, 18);
    let src = mover(&map_decl("m", "ram", &g), 8, 0, 46);
    let cams = frames_match(&src, 92, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(352, 0)), "reached the map's far side");
    assert_eq!(cams.last(), Some(&(0, 0)));
}

#[test]
fn a_64_row_ram_map_streams_down_and_back_from_its_shadow() {
    let g = pattern(20, 64);
    let src = mover(&map_decl("m", "ram", &g), 0, 8, 46);
    let cams = frames_match(&src, 92, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(0, 368)));
}

#[test]
fn a_64_by_64_ram_map_streams_diagonally_from_its_shadow() {
    // The most a generated floor of this size asks: 4,096 shadow bytes,
    // columns and rows gained in one tick, each row two runs where the
    // ring wraps.
    let g = pattern(64, 64);
    let src = mover(&map_decl("m", "ram", &g), 5, 5, 74);
    let cams = frames_match(&src, 148, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(352, 368)));
    assert_eq!(cams.last(), Some(&(0, 0)));
}

/// `g` with cell (`c`, `r`) set to `wall`.
fn with(mut g: Grid, cells: &[(usize, usize, bool)]) -> Grid {
    for &(c, r, wall) in cells {
        g[r][c] = wall;
    }
    g
}

/// The scene writes the shadow as a generator would: cells far outside the
/// ring in its start body, so the first tick draws what the ring holds
/// and the rest wait for their columns; then, while the camera scrolls
/// right, a cell in the ring and one the ring has left, and a cell the
/// ring will hold, each flipped from the pattern.
#[test]
fn cells_written_inside_and_outside_the_ring_are_drawn_as_the_shadow_holds_them() {
    let g = pattern(64, 18);
    let flip = |c: usize, r: usize| (c, r, !g[r][c]);
    let src = format!(
        "{HEAD}{}var t: u16 = 0
scene Level {{
  map m
  settile(m, 50, 3, {a})
  settile(m, 60, 9, {b})
  settile(m, 2, 4, {c})
  every frame {{
    t += 1
    if t <= 46 {{ camera.x += 8 }}
    if t == 20 {{
      settile(m, 20, 5, {d})
      settile(m, 1, 6, {e})
    }}
    if t == 30 {{ settile(m, 56, 7, {f}) }}
    if t > 46 {{ camera.x -= 8 }}
  }}
  wait 9999
}}
start Level
",
        map_decl("m", "ram", &g),
        a = kind(!g[3][50]),
        b = kind(!g[9][60]),
        c = kind(!g[4][2]),
        d = kind(!g[5][20]),
        e = kind(!g[6][1]),
        f = kind(!g[7][56]),
    );
    let at_start = with(g.clone(), &[flip(50, 3), flip(60, 9), flip(2, 4)]);
    let at_20 = with(at_start.clone(), &[flip(20, 5), flip(1, 6)]);
    let at_30 = with(at_20.clone(), &[flip(56, 7)]);
    // `want(t)` is the grid after tick t's writes land: tick t sets what
    // the program's counter reaches t + 1.
    let cams = frames_match(&src, 92, 18, &|t| {
        Some(match t {
            0..=18 => at_start.clone(),
            19..=28 => at_20.clone(),
            _ => at_30.clone(),
        })
    });
    assert!(cams.contains(&(352, 0)));
}

/// `wall` or `empty`, as `HEAD`'s tileset names them.
fn kind(wall: bool) -> &'static str {
    if wall { "ts.wall" } else { "ts.empty" }
}

/// `tile_at` and `props_at` read the shadow as ever, at cells past the
/// hardware map, and `settile` reads back.
#[test]
fn a_ram_map_past_the_hardware_map_reads_back_what_the_program_wrote() {
    let g = pattern(64, 18);
    let was = g[3][50];
    let src = format!(
        "tiles ts (empty, wall)\n{}var here: ts.Tile = ts.empty
scene Level {{
  map m
  settile(m, 50, 3, {})
  here = tile_at(m, 50, 3)
  wait 9999
}}
start Level
test T \"the written cell reads back\" in Level {{
  tick 2
  expect here == {}
}}
",
        map_decl("m", "ram", &g),
        kind(!was),
        kind(!was),
    );
    let out = outcomes(&src);
    assert!(!out.is_empty());
    for (name, outcome) in out {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

/// A `ram` map past the screen with legend spawns keeps its stop: the
/// points are made from the declaration, which the streamer of a shadow
/// does not rule on (05 ▸ Spawn points in maps; leaf MbIu2X).
#[test]
fn a_ram_map_past_the_screen_with_legend_spawns_is_still_refused() {
    let src = format!(
        "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {{
  loop {{ yield }}
}}
pool ws: W[2]
map m cell 8 ram legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}w
\"\"\"
scene Level {{
  map m
  every frame {{ camera.x += 1 }}
  wait 9999
}}
start Level
",
        ".".repeat(40)
    );
    let files = crate::support::parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let err = match ldh_interp::Interp::new(&checked) {
        Err(e) => e.to_string(),
        Ok(mut i) => i.tick(&[]).expect_err("the first tick stops").to_string(),
    };
    assert!(err.contains("spawn points in a `ram` map"), "{err}");
}
