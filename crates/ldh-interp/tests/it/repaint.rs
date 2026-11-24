//! `repaint(m, x, y)` (05 ▸ Maps): the map's own current tile for the cell
//! put back on the background, as `settile(m, x, y, tile_at(m, x, y))`
//! would: the same queued byte where the scene shows the map, the same
//! `edits` log entry, the same stops. Each test runs a program written
//! with `repaint` beside the same program written with the statement it
//! stands for, and compares every tick's picture, or the error that stops
//! it.

use ldh_interp::Interp;

use crate::stream_view::{HEAD, art};
use crate::support::{check, parse_clean};

/// `map NAME` of a 4 × 2 grid, `#` a wall and `.` empty, with `storage`.
fn grid(name: &str, storage: &str) -> String {
    format!(
        "map {name} cell 8 {storage} legend {{ '.': empty, '#': wall }} \"\"\"\n#.#.\n.#.#\n\"\"\"\n"
    )
}

/// A scene showing map `m` that runs `body` after its first tick.
fn scene(decls: &str, body: &str) -> String {
    format!("{HEAD}{decls}scene Level {{\n  map m\n  wait 1\n{body}  wait 99\n}}\nstart Level\n")
}

/// What each tick showed, cell by cell over the grid's place on the screen
/// (the shade at each cell's middle), until the tick that stopped the run,
/// whose error is the last entry.
fn run(src: &str, ticks: u32) -> Vec<Result<Vec<u8>, String>> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{src}\n{errors:?}");
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let art = art();
    let mut out = Vec::new();
    for _ in 0..ticks {
        if let Err(e) = interp.tick(&[]) {
            out.push(Err(e.to_string()));
            break;
        }
        let f = interp.frame(&art);
        let mut shades = Vec::new();
        for cy in 0..3u16 {
            for cx in 0..5u16 {
                shades.push(f.shade(cx * 8 + 4, cy * 8 + 4));
            }
        }
        out.push(Ok(shades));
    }
    out
}

/// `with` and `without` run alike, for `ticks` ticks.
#[track_caller]
fn alike(decls: &str, body: &str, stands_for: &str, ticks: u32) -> Vec<Result<Vec<u8>, String>> {
    let with = run(&scene(decls, body), ticks);
    let without = run(&scene(decls, stands_for), ticks);
    assert_eq!(with, without, "{body} against {stands_for}");
    with
}

fn shade(run: &[Result<Vec<u8>, String>], tick: usize, cx: usize, cy: usize) -> u8 {
    run[tick].as_ref().expect("a picture")[cy * 5 + cx]
}

#[test]
fn repaint_puts_the_current_tile_back_not_the_datas() {
    // Cell (1, 0) is `empty` in the data, a wall since the `settile`; the
    // `clear(bg)` blanked the background; the repaint restores the wall
    // there and nowhere else.
    let got = alike(
        &grid("m", "ram"),
        "  settile(m, 1, 0, ts.wall)\n  cut { clear(bg) }\n  wait 1\n  repaint(m, 1, 0)\n",
        "  settile(m, 1, 0, ts.wall)\n  cut { clear(bg) }\n  wait 1\n  settile(m, 1, 0, tile_at(m, 1, 0))\n",
        6,
    );
    // Tick 0: the picture; tick 1: the settile; tick 2: the clear (a cut
    // draws at once); tick 3: the repaint.
    assert_eq!(shade(&got, 1, 1, 0), 3, "the settile's wall");
    assert_eq!(shade(&got, 2, 1, 0), 0, "blanked");
    assert_eq!(shade(&got, 3, 1, 0), 3, "the wall is back");
    assert_eq!(shade(&got, 3, 0, 0), 0, "the data's wall cell is not drawn");
    assert_eq!(shade(&got, 3, 2, 0), 0, "nor the other");
}

#[test]
fn repaint_of_an_edits_map_logs_the_cell_as_settile_does() {
    // Two cells in a log of two: a third distinct cell overflows it, the
    // same stop either way, and the first two take no more room when they
    // are repainted again.
    let body = |call: &dyn Fn(u8, u8) -> String| {
        format!(
            "  {}\n  {}\n  {}\n  {}\n  wait 1\n  {}\n",
            call(0, 0),
            call(1, 0),
            call(0, 0),
            call(1, 0),
            call(2, 0),
        )
    };
    let repaint = |x: u8, y: u8| format!("repaint(m, {x}, {y})");
    let settile = |x: u8, y: u8| format!("settile(m, {x}, {y}, tile_at(m, {x}, {y}))");
    let decls = grid("m", "edits 2");
    let with = run(&scene(&decls, &body(&repaint)), 6);
    let without = run(&scene(&decls, &body(&settile)), 6);
    assert_eq!(with, without);
    let stop = with.last().expect("ran").as_ref().expect_err("a stop");
    assert!(stop.contains("edits"), "the log's overflow: {stop}");
}

#[test]
fn repaint_of_an_edits_map_the_scene_does_not_show_logs_and_draws_nothing() {
    let decls = format!("{}{}", grid("m", "edits 2"), grid("n", "ram"));
    let src = |call: &str| {
        format!(
            "{HEAD}{decls}scene Level {{\n  map n\n  wait 1\n  {call}\n  wait 99\n}}\nstart Level\n"
        )
    };
    let with = run(&src("repaint(m, 2, 1)"), 4);
    let without = run(&src("settile(m, 2, 1, tile_at(m, 2, 1))"), 4);
    assert_eq!(with, without);
    assert!(with.iter().all(Result::is_ok), "{with:?}");
}

#[test]
fn repaint_stops_outside_the_map_as_settile_does() {
    for (x, y) in [(4, 0), (0, 2), (-1, 0), (0, -1), (200, 1)] {
        let got = alike(
            &grid("m", "ram"),
            &format!("  repaint(m, {x}, {y})\n"),
            &format!("  settile(m, {x}, {y}, tile_at(m, {x}, {y}))\n"),
            3,
        );
        assert!(
            got.last().is_some_and(Result::is_err),
            "({x}, {y}): {got:?}"
        );
    }
}

#[test]
fn repaint_of_a_map_with_neither_ram_nor_edits_stops_as_settile_does() {
    let got = run(&scene(&grid("m", ""), "  repaint(m, 1, 0)\n"), 4);
    let err = got.last().expect("ran").as_ref().expect_err("a stop");
    assert!(err.contains("neither `ram` nor `edits`"), "{err}");
}

#[test]
fn repaint_of_a_double_map_stops_as_settile_does() {
    let got = run(&scene(&grid("m", "ram double"), "  repaint(m, 1, 0)\n"), 4);
    let err = got.last().expect("ran").as_ref().expect_err("a stop");
    assert!(err.contains("`double` map"), "{err}");
}

#[test]
fn repaint_changes_no_cell() {
    // Whatever a test reads after, the cell is as it was.
    let src = format!(
        "{}test T \"unchanged\" in Level {{\n  tick 2\n  expect tile_at(m, 0, 0) == ts.wall\n  expect tile_at(m, 1, 0) == ts.empty\n}}\n",
        scene(
            &grid("m", "ram"),
            "  settile(m, 0, 0, ts.wall)\n  repaint(m, 0, 0)\n  repaint(m, 1, 0)\n"
        )
    );
    for (name, outcome) in
        crate::waits::outcomes(&src.replacen("game G { target: dmg, edition: 1 }\n", "", 1))
    {
        assert_eq!(outcome, ldh_interp::TestOutcome::Passed, "test {name}");
    }
}
