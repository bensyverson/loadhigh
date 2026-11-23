//! Canvases on the interpreter (04 §7 ▸ Canvases, Revision 1543, with the
//! Hundred-twenty-eighth round 1's trickle; 06 Revision 1545): the buffer
//! and the seven built-ins pixel by pixel, the trickle in the room the
//! tick's other writes leave, the copy at a cut's end and a scene's first
//! tick, `pending`, where a canvas lives (one scene's state or the
//! program's), a `saved` canvas's record, and the trace's `canvases`.

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::ast::AssetId;
use ldh_ir::canvas::{self, Canvas};
use ldh_ir::{CanvasRecord, TraceRecord};

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

#[track_caller]
fn stop(src: &str, ticks: u32) -> RunError {
    let files = parse_clean("t.ldh", src);
    match run(&files, &input(ticks, &[])) {
        Err(e) => e,
        Ok(r) => panic!("ran {} records", r.len()),
    }
}

fn pad(rec: &TraceRecord, name: &str) -> CanvasRecord {
    rec.canvases.as_ref().expect("canvases")[name]
}

fn var(rec: &TraceRecord, name: &str) -> i64 {
    rec.vars[name]
}

/// A model buffer of a `w`×`h` canvas with `pixels` set.
fn buffer(w: u8, h: u8, pixels: &[(u16, u16, u8)]) -> Vec<u8> {
    let c = Canvas {
        asset: AssetId(0),
        cols: w / 8,
        rows: h / 8,
        saved: false,
        scene: None,
    };
    let mut b = vec![0u8; c.bytes()];
    for &(x, y, ink) in pixels {
        let (at, mask) = c.pixel_at(x, y).expect("inside");
        for (plane, bit) in [(0, 1), (1, 2)] {
            if ink & bit != 0 {
                b[at + plane] |= mask;
            } else {
                b[at + plane] &= !mask;
            }
        }
    }
    b
}

#[test]
fn a_canvas_is_ink_0_from_power_on_and_traced_by_name() {
    let r = records(
        "canvas pad 16x16\nscene S {\n  blit(pad, 0, 0)\n  loop { yield }\n}\nstart S\n",
        2,
    );
    let want = CanvasRecord {
        dirty: 0,
        sum: canvas::sum(&buffer(16, 16, &[])),
    };
    assert_eq!(pad(&r[0], "pad"), want);
    assert_eq!(pad(&r[1], "pad"), want);
}

#[test]
fn a_program_with_no_canvas_traces_none() {
    let r = records("scene S {\n  loop { yield }\n}\nstart S\n", 1);
    assert_eq!(r[0].canvases, None);
}

#[test]
fn plot_sets_one_pixel_that_ink_at_reads_back_at_once() {
    let r = records(
        "canvas pad 16x16\nvar got: u8 = 0\nvar was: u8 = 9\nscene S {\n  was = ink_at(pad, 9, 3)\n  plot(pad, 9, 3, 2)\n  got = ink_at(pad, 9, 3)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert_eq!((var(&r[0], "was"), var(&r[0], "got")), (0, 2));
    assert_eq!(
        pad(&r[0], "pad").sum,
        canvas::sum(&buffer(16, 16, &[(9, 3, 2)]))
    );
}

#[test]
fn tiles_are_numbered_column_by_column_in_the_checksum() {
    // (8, 0) is tile 2 of a 2-by-2 canvas (the second column's first),
    // (0, 8) tile 1: the sum tells the two numberings apart.
    let r = records(
        "canvas pad 16x16\nscene S {\n  plot(pad, 8, 0, 3)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    let mut row_major = vec![0u8; 64];
    row_major[16] = 0x80;
    row_major[17] = 0x80;
    let s = pad(&r[0], "pad").sum;
    assert_eq!(s, canvas::sum(&buffer(16, 16, &[(8, 0, 3)])));
    assert_ne!(s, canvas::sum(&row_major));
}

#[test]
fn hline_vline_and_fill_set_their_runs_ends_included() {
    let r = records(
        "canvas pad 16x16\nscene S {\n  fill(pad, 1)\n  hline(pad, 2, 5, 7, 3)\n  vline(pad, 12, 9, 10, 2)\n  hline(pad, 6, 5, 0, 0)\n  vline(pad, 0, 4, 3, 0)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    let mut px: Vec<(u16, u16, u8)> = (0..16)
        .flat_map(|y| (0..16).map(move |x| (x, y, 1)))
        .collect();
    px.extend((2..=5).map(|x| (x, 7, 3)));
    px.extend((9..=10).map(|y| (12, y, 2)));
    assert_eq!(pad(&r[0], "pad").sum, canvas::sum(&buffer(16, 16, &px)));
}

#[test]
fn drawing_off_the_canvas_clips_silently() {
    let r = records(
        "canvas pad 16x16\nscene S {\n  plot(pad, 16, 0, 3)\n  plot(pad, 0, 200, 3)\n  hline(pad, 14, 40, 15, 2)\n  vline(pad, 15, 14, 255, 1)\n  hline(pad, 3, 9, 16, 3)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    let px = [(14, 15, 2), (15, 14, 1), (15, 15, 1)];
    assert_eq!(pad(&r[0], "pad").sum, canvas::sum(&buffer(16, 16, &px)));
}

#[test]
fn extent_finds_the_last_pixel_of_a_run_each_way() {
    let r = records(
        "canvas pad 16x16\nvar r: u8 = 0\nvar l: u8 = 0\nvar edge: u8 = 0\nvar lone: u8 = 0\nscene S {\n  hline(pad, 3, 9, 4, 1)\n  r = extent(pad, 5, 4, 1)\n  l = extent(pad, 5, 4, -1)\n  edge = extent(pad, 10, 4, 1)\n  lone = extent(pad, 9, 4, 1)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    let got = ["r", "l", "edge", "lone"].map(|v| var(&r[0], v));
    assert_eq!(got, [9, 3, 15, 9]);
}

#[test]
fn an_ink_past_3_stops_the_run() {
    let e = stop(
        "canvas pad 16x16\nvar k: u8 = 4\nscene S {\n  plot(pad, 0, 0, k)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert!(
        matches!(
            e,
            RunError::Debug {
                check: DebugCheck::CanvasInk { ink: 4 },
                ..
            }
        ),
        "{e:?}"
    );
}

#[test]
fn a_read_outside_the_canvas_stops_the_run_as_a_bounds_check() {
    let e = stop(
        "canvas pad 16x16\nvar x: u8 = 16\nvar got: u8 = 0\nscene S {\n  got = ink_at(pad, x, 0)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert!(
        matches!(
            e,
            RunError::Debug {
                check: DebugCheck::Bounds { index: 16, len: 16 },
                ..
            }
        ),
        "{e:?}"
    );
    // And a read inside still runs.
    let r = records(
        "canvas pad 16x16\nvar x: u8 = 15\nvar got: u8 = 9\nscene S {\n  got = ink_at(pad, x, 15)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert_eq!(var(&r[0], "got"), 0);
}

#[test]
fn an_extent_step_other_than_one_each_way_stops_the_run() {
    let e = stop(
        "canvas pad 16x16\nvar s: i8 = 2\nvar got: u8 = 0\nscene S {\n  got = extent(pad, 0, 0, s)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert!(
        matches!(
            e,
            RunError::Debug {
                check: DebugCheck::CanvasStep { step: 2 },
                ..
            }
        ),
        "{e:?}"
    );
}

/// A canvas the scene draws after its first tick, so the trickle runs.
fn trickled(body: &str, ticks: u32) -> Vec<TraceRecord> {
    records(
        &format!(
            "canvas pad 128x96\nvar left: u8 = 0\nscene S {{\n  blit(pad, 2, 1)\n  wait 1\n{body}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        ticks,
    )
}

#[test]
fn the_trickle_queues_seven_tiles_a_tick_with_nothing_else_written() {
    let r = trickled("  fill(pad, 1)", 4);
    let dirty: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    // Record 2 is the tick that filled: 192 dirty less its 7.
    assert_eq!(dirty, [0, 185, 178, 171]);
}

#[test]
fn the_trickle_takes_only_the_room_the_ticks_other_writes_leave() {
    // A 20-cell text row (charged 20 + 5) leaves (170 − 8 − 25) ÷ 21 = 6.
    let r = trickled(
        "  fill(pad, 1)\n  text \"ABCDEFGHIJKLMNOPQRST\" at (0, 16)",
        3,
    );
    let dirty: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    assert_eq!(dirty, [0, 186, 179]);
}

#[test]
fn drawing_the_same_ink_again_marks_nothing_dirty() {
    let r = trickled(
        "  plot(pad, 0, 0, 0)\n  hline(pad, 0, 127, 5, 0)\n  fill(pad, 0)",
        2,
    );
    assert_eq!(pad(&r[1], "pad").dirty, 0);
}

#[test]
fn the_scenes_first_tick_lands_every_dirty_tile() {
    let r = records(
        "canvas pad 128x96\nscene S {\n  fill(pad, 2)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert_eq!(pad(&r[0], "pad").dirty, 0);
}

#[test]
fn a_cut_lands_every_dirty_tile_when_its_body_ends() {
    let r = trickled("  fill(pad, 1)\n  cut { fill(pad, 3) }", 4);
    let dirty: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    assert_eq!(dirty[3], 0, "{dirty:?}");
    assert_eq!(pad(&r[3], "pad").sum, canvas::sum(&vec![0xFF; 3072]));
}

#[test]
fn pending_is_true_while_a_tile_is_dirty() {
    // 192 tiles at 7 a tick: the 28th trickled tick queues the last.
    let r = trickled(
        "  fill(pad, 1)\n  while pad.pending max 255 {\n    left += 1\n    yield\n  }",
        40,
    );
    let done = r
        .iter()
        .position(|x| pad(x, "pad").dirty == 0 && x.tick > 1);
    assert_eq!(done, Some(28));
    assert_eq!(var(r.last().expect("records"), "left"), 28);
}

#[test]
fn a_canvas_one_scene_names_is_ink_0_again_at_each_start_of_it() {
    let src = "canvas pad 16x16\nvar starts: u8 = 0\nvar seen: u8 = 9\nscene S {\n  seen = ink_at(pad, 0, 0)\n  plot(pad, 0, 0, 3)\n  starts += 1\n  wait 1\n  if starts < 2 { goto S }\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 4);
    let last = r.last().expect("records");
    assert_eq!((var(last, "starts"), var(last, "seen")), (2, 0));
}

#[test]
fn a_canvas_two_scenes_name_keeps_its_pixels_across_a_goto() {
    let src = "canvas pad 16x16\nvar seen: u8 = 9\nscene A {\n  plot(pad, 0, 0, 3)\n  wait 1\n  goto B\n}\nscene B {\n  seen = ink_at(pad, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 4);
    assert_eq!(var(r.last().expect("records"), "seen"), 3);
}

#[test]
fn a_saved_canvas_restores_its_pixels_and_trickles_them_back() {
    let src = format!(
        "{GAME}canvas pad 16x16 saved\nvar seen: u8 = 9\nscene S {{\n  plot(pad, 3, 3, 2)\n  save(0)\n  fill(pad, 0)\n  wait 1\n  restore(0)\n  seen = ink_at(pad, 3, 3)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 2);
    assert_eq!(var(&r[1], "seen"), 2);
    // Every one of its four tiles marked dirty, all queued in the room.
    assert_eq!(pad(&r[1], "pad").dirty, 0);
    assert_eq!(
        pad(&r[1], "pad").sum,
        canvas::sum(&buffer(16, 16, &[(3, 3, 2)]))
    );
}

#[test]
fn a_restore_marks_every_tile_of_a_large_canvas_dirty() {
    let src = format!(
        "{GAME}canvas pad 128x96 saved\nscene S {{\n  blit(pad, 0, 0)\n  save(0)\n  wait 1\n  restore(0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 2);
    assert_eq!(pad(&r[1], "pad").dirty, 192 - 7);
}

#[test]
fn only_the_canvases_the_scene_names_trickle() {
    // Restored in a scene that never names it, the canvas keeps its marks
    // until a scene that names it starts: it has no slots here.
    let src = format!(
        "{GAME}canvas pad 128x96 saved\nscene S {{\n  save(0)\n  wait 1\n  restore(0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 3);
    let dirty: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    assert_eq!(dirty, [0, 192, 192]);
}

#[test]
fn width_and_height_read_through_a_handle() {
    let r = records(
        "canvas pad 24x16\nvar w: u8 = 0\nvar h: u8 = 0\nproc sides(c: canvas) {\n  w = c.width\n  h = c.height\n}\nscene S {\n  sides(pad)\n  loop { yield }\n}\nstart S\n",
        1,
    );
    assert_eq!((var(&r[0], "w"), var(&r[0], "h")), (24, 16));
}

#[test]
fn std_draws_line_task_draws_its_pixels_rate_a_tick() {
    // A diagonal of 8 pixels at 4 a tick, awaited to its end.
    let src = "use std.draw\ncanvas pad 16x16\nvar end: u8 = 9\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  await draw.line(pad, 0, 0, 7, 7, 3, 4)\n  end = ink_at(pad, 7, 7)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 4);
    assert_eq!(var(r.last().expect("records"), "end"), 3);
    let px: Vec<(u16, u16, u8)> = (0..8).map(|i| (i, i, 3)).collect();
    assert_eq!(
        pad(r.last().expect("records"), "pad").sum,
        canvas::sum(&buffer(16, 16, &px))
    );
}
