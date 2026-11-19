//! Review rv145's probes of commit 2fafbd0c, the camera streamer brought
//! to the Ninety-ninth round: the ring on both axes, catch-up within B,
//! the camera-speed check, the band and despawn line on every scrolled
//! axis, and `clear_edits`.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::stream_view::{Grid, HEAD, error_of, frames_match, map_decl, pattern};
use crate::waits::outcomes;

/// A scene showing map `m` (declared by `map`) that sets the camera to
/// each of `path`'s positions on consecutive ticks, then holds.
fn walk(map: &str, path: &[(i64, i64)]) -> String {
    let steps: String = path
        .iter()
        .map(|(x, y)| format!("  camera.x = {x}\n  camera.y = {y}\n  wait 1\n"))
        .collect();
    format!("{HEAD}{map}scene Level {{\n  map m\n{steps}  wait 9999\n}}\nstart Level\n")
}

/// A deterministic wandering path inside a `cols` × `rows` map: each axis
/// moves at most `step` px a tick and turns back now and then.
fn wander(cols: i64, rows: i64, step: i64, n: usize, seed: u64) -> Vec<(i64, i64)> {
    let (max_x, max_y) = (cols * 8 - 160, rows * 8 - 144);
    let mut s = seed;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 33) as i64
    };
    let (mut x, mut y, mut dx, mut dy) = (0i64, 0i64, step, step);
    let mut out = Vec::new();
    for _ in 0..n {
        if next() % 9 == 0 {
            dx = -dx;
        }
        if next() % 7 == 0 {
            dy = -dy;
        }
        let mx = next() % (step + 1);
        let my = next() % (step + 1);
        x += dx.signum() * mx;
        y += dy.signum() * my;
        if !(0..=max_x).contains(&x) {
            dx = -dx;
            x = x.clamp(0, max_x);
        }
        if !(0..=max_y).contains(&y) {
            dy = -dy;
            y = y.clamp(0, max_y);
        }
        out.push((x, y));
    }
    out
}

#[test]
#[ignore = "pre-release: about 2 s alone; the row and column streamer tests and rv145's 32-by-40 map stay warm"]
fn prerelease_a_wandering_camera_on_a_64_by_64_map_always_shows_the_map() {
    // Both axes ringed; reversals within the lead, a column and a row
    // gained in one tick, and 32-row columns that split over two ticks.
    let g = pattern(64, 64);
    let path = wander(64, 64, 4, 150, 7);
    let src = walk(&map_decl("m", "", &g), &path);
    frames_match(&src, 152, 18, &|_| Some(g.clone()));
}

#[test]
#[ignore = "pre-release: about 1.7 s alone; rv142's 33-column map and rv145's 32-by-40 map stay warm"]
fn prerelease_a_33_by_33_map_scrolls_to_its_far_corner_and_back() {
    // The ring's smallest moves: start 0 or 1 on each axis, column 32 and
    // row 32 at hardware column and row 0.
    let g = pattern(33, 33);
    let mut path: Vec<(i64, i64)> = (1..=104).map(|i| (i, i.min(120))).collect();
    path.extend((0..104).rev().map(|i| (i, i)));
    let src = walk(&map_decl("m", "", &g), &path);
    let cams = frames_match(&src, 210, 18, &|_| Some(g.clone()));
    assert!(cams.contains(&(104, 104)), "reached the far corner");
}

#[test]
fn a_32_wide_40_tall_map_rings_only_its_rows() {
    // x scrolls (32 > 20) but the hardware map holds every column.
    let g = pattern(32, 40);
    let path = wander(32, 40, 4, 120, 11);
    let src = walk(&map_decl("m", "", &g), &path);
    frames_match(&src, 122, 18, &|_| Some(g.clone()));
}

/// A 64 × 40 map of the pattern, `edits 8`, its scene's script `body`.
fn split_scene(body: &str) -> String {
    format!(
        "{HEAD}{}scene Level {{\n  map m\n{body}  wait 9999\n}}\nstart Level\n",
        map_decl("m", "edits 8", &pattern(64, 40))
    )
}

fn kind(g: &Grid, c: usize, r: usize) -> &'static str {
    if g[r][c] { "wall" } else { "empty" }
}

#[test]
fn settiles_on_a_split_columns_queued_and_waiting_parts_are_drawn() {
    // camera.x = 48 gains column 32, 32 rows (192 > 162): rows 0 to 26
    // queue that tick, rows 27 to 31 the next. In that next tick, before
    // phase 6, settile one cell of each part; then the camera shows column
    // 32 (hardware column 0) and rows 27 to 31.
    let mut g = pattern(64, 40);
    g[3][32] = !g[3][32];
    g[29][32] = !g[29][32];
    let body = format!(
        "  wait 2\n  camera.x = 48\n  wait 1\n  settile(m, 32, 3, ts.{a})\n  settile(m, 32, 29, ts.{b})\n  wait 2\n  camera.x = 100\n  wait 2\n  camera.y = 100\n  wait 99\n",
        a = kind(&g, 32, 3),
        b = kind(&g, 32, 29),
    );
    frames_match(&split_scene(&body), 12, 18, &|_| Some(g.clone()));
}

#[test]
fn clear_edits_on_a_split_columns_waiting_part_redraws_the_data() {
    // Row 29 of column 32 is edited before the column enters the ring and
    // cleared while that part is still due: the due part reads the data.
    let g = pattern(64, 40);
    let flip = |c: usize, r: usize| if g[r][c] { "empty" } else { "wall" };
    let body = format!(
        "  settile(m, 32, 29, ts.{})\n  settile(m, 32, 3, ts.{})\n  wait 2\n  camera.x = 48\n  wait 1\n  clear_edits(m)\n  wait 2\n  camera.x = 100\n  wait 2\n  camera.y = 100\n  wait 99\n",
        flip(32, 29),
        flip(32, 3)
    );
    frames_match(&split_scene(&body), 12, 18, &|_| Some(g.clone()));
}

#[test]
fn clear_edits_twice_and_on_an_empty_log_do_nothing_more() {
    let g = pattern(64, 40);
    let flip = |c: usize, r: usize| if g[r][c] { "empty" } else { "wall" };
    let body = format!(
        "  clear_edits(m)\n  wait 1\n  settile(m, 4, 4, ts.{})\n  wait 1\n  clear_edits(m)\n  clear_edits(m)\n  wait 1\n  clear_edits(m)\n  wait 99\n",
        flip(4, 4)
    );
    let mut flipped = g.clone();
    flipped[4][4] = !flipped[4][4];
    frames_match(&split_scene(&body), 6, 18, &|t| match t {
        // The settile's tick lands its cell; the clear's lands it back.
        1 => Some(flipped.clone()),
        0 | 2.. => Some(g.clone()),
    });
}

#[test]
fn a_goto_with_lines_still_due_shows_the_new_scenes_map_whole() {
    // Diagonal at 8 px for six ticks leaves split columns due, then a goto
    // to a scene showing the same map from (0, 0).
    let g = pattern(64, 64);
    let src = format!(
        "{HEAD}{}scene Level {{
  map m
  every frame {{ camera.x += 8; camera.y += 8 }}
  wait 6
  goto Other
}}
scene Other {{
  map m
  every frame {{ camera.x += 2 }}
  wait 9999
}}
start Level
",
        map_decl("m", "", &g)
    );
    frames_match(&src, 30, 18, &|_| Some(g.clone()));
}

#[test]
fn an_actor_off_the_side_of_a_map_that_scrolls_only_vertically_is_kept() {
    // A 20 × 64 map scrolls on y alone: no despawn line on x, so a point's
    // actor that walks 6 tiles past the right edge stays.
    let rows: Vec<String> = (0..64)
        .map(|r| {
            (0..20)
                .map(|c| if (c, r) == (2, 3) { 'w' } else { '.' })
                .collect()
        })
        .collect();
    let src = format!(
        "sprite s 8x8 (a)
tiles ts (empty)
actor W 8x8 sprite s {{
  wait 2
  pos.x = 208
  wait 9999
}}
pool ws: W[4]
map tall cell 8 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
scene Level {{
  map tall
  wait 9999
}}
start Level
test T \"kept\" in Level {{
  tick 6
  expect any(ws, it.pos.x == 208)
}}
",
        rows.join("\n")
    );
    for (name, outcome) in outcomes(&src) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

#[test]
fn the_camera_speed_check_fires_on_a_fast_diagonal() {
    // 64 × 64 at 24 px a tick each way gains three 32-row columns a tick
    // (576 charged) besides three rows, far past 162: the lead runs out.
    let g = pattern(64, 64);
    let path: Vec<(i64, i64)> = (1..=14).map(|i| (i * 24, i * 24)).collect();
    let src = walk(&map_decl("m", "", &g), &path);
    match error_of(&src, 20) {
        Some(RunError::Debug {
            check: DebugCheck::CameraTooFast { .. },
            ..
        }) => {}
        e => panic!("expected camera_too_fast, got {e:?}"),
    }
}

#[test]
fn rows_alone_at_three_rows_a_tick_keep_up() {
    // Only rows: three a tick, each one entry of 32 (the ring starts at
    // column 0 on a 20-column map, no wrap) charged 37, 111 of 162.
    let g = pattern(20, 64);
    let path: Vec<(i64, i64)> = (1..=15).map(|i| (0, i * 24)).collect();
    let src = walk(&map_decl("m", "", &g), &path);
    frames_match(&src, 18, 18, &|_| Some(g.clone()));
}

#[test]
fn a_teleport_while_faded_out_is_not_shown_early() {
    // `await fade out` leaves the screen blank; the camera jumps past the
    // lead; the streamer has 40 ticks to catch up before `fade in`. The
    // screen shows nothing until then, so no undrawn line is ever shown.
    let g = pattern(64, 17);
    let src = format!(
        "{HEAD}{}scene Level {{
  map m
  wait 2
  await fade out 4
  camera.x = 300
  wait 40
  await fade in 4
  wait 9999
}}
start Level
",
        map_decl("m", "", &g)
    );
    let files = crate::support::parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let mut interp = ldh_interp::Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let art = crate::stream_view::art();
    for t in 0..60u32 {
        let r = interp.tick(&[]);
        if (6..46).contains(&t) {
            let f = interp.frame(&art);
            let first = f.shades[0];
            assert!(
                f.shades.iter().all(|&s| s == first),
                "tick {t}: the screen is not blank"
            );
        }
        if let Err(e) = r {
            panic!("tick {t}: {e:?}");
        }
    }
}

#[test]
fn lines_the_ring_gives_up_stop_costing_room() {
    // From 200 (ring 20..51) right five columns to 240 (gains 52 to 56),
    // then back to 200 two ticks later (gives up 52 to 56, gains 24 down
    // to 20), then left to 168 two ticks after that (screen 21..40). The
    // room, 27 one-byte entries a tick, lands 24, 23, 22 and 21 by then
    // only if 55's and 56's unqueued rows were dropped with them.
    let g = pattern(64, 17);
    let src = format!(
        "{HEAD}{}scene Level {{\n  map m\n  cut {{ camera.x = 200 }}\n  wait 2\n  camera.x = 240\n  wait 2\n  camera.x = 200\n  wait 2\n  camera.x = 168\n  wait 99\n}}\nstart Level\n",
        map_decl("m", "", &g)
    );
    frames_match(&src, 12, 17, &|_| Some(g.clone()));
}

#[test]
fn a_diagonal_move_queues_its_columns_before_its_rows() {
    // From (80, 80) to (120, 120) gains columns 37 to 41 and rows 37 to
    // 41; columns first, so 27 of column 37's 32 rows fill the tick. The
    // next tick's move down to 160 shows row 37 while it is still due.
    // Rows first would have landed rows 37 to 39 in the jump's tick.
    let g = pattern(64, 64);
    let src = format!(
        "{HEAD}{}scene Level {{\n  map m\n  cut {{ camera = (80, 80) }}\n  wait 2\n  camera = (120, 120)\n  wait 1\n  camera.y = 160\n  wait 99\n}}\nstart Level\n",
        map_decl("m", "", &g)
    );
    match error_of(&src, 10) {
        Some(RunError::Debug {
            check: DebugCheck::CameraTooFast { axis, line },
            ..
        }) => assert_eq!((axis, line), (ldh_target::stream::Axis::Y, 37)),
        e => panic!("expected camera_too_fast on row 37, got {e:?}"),
    }
}
