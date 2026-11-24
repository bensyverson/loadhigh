//! Review rv263's probes of commit d38d986c (canvases on the interpreter), kept as
//! regression tests of its fixes (leaf `7alxOA`): F1 the trickle's room behind a
//! backlog, F2 and F6 the start's marks and first trickle, F3 the canvas save
//! tags, F4 one linear naming walk. F5's probe stays red, filed.

use ldh_ir::canvas;
use ldh_ir::{CanvasRecord, TraceRecord};

use crate::support::{check, input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

fn pad(rec: &TraceRecord, name: &str) -> CanvasRecord {
    rec.canvases.as_ref().expect("canvases")[name]
}

fn var(rec: &TraceRecord, name: &str) -> i64 {
    rec.vars[name]
}

fn dirty_by_tick(r: &[TraceRecord]) -> Vec<(String, u16)> {
    r.iter()
        .map(|x| (x.scene.clone(), pad(x, "pad").dirty))
        .collect()
}

/// 04 §7 ▸ Canvases (Revisions 1620 and 1624; review rv263 F2 and F6): a scene start
/// marks every tile of each canvas the scene names dirty, and the canvas
/// first trickles in the scene's first tick's phase 6, not the `goto`'s.
/// Record k is the state after tick k, so the record of the `goto`'s tick
/// holds all 192 tiles dirty (A names no canvas, so it marks none), and
/// a plain start's first tick, drained with the display off, lands them
/// all. A start that marked nothing would show 0 there.
#[test]
fn rv263_a_scene_start_marks_every_tile_and_its_first_tick_lands_them() {
    let src = "canvas pad 128x96\nscene A {\n  wait 1\n  goto B\n}\nscene B {\n  blit(pad, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 5);
    let got = dirty_by_tick(&r);
    let want: Vec<(String, u16)> = [("A", 0), ("B", 192), ("B", 0), ("B", 0), ("B", 0)]
        .map(|(s, d)| (s.to_owned(), d))
        .into();
    assert_eq!(got, want);
}

/// A canvas that is program state (two scenes name it) keeps its pixels
/// across the `goto`, and the start marks its tiles dirty again.
#[test]
fn rv263_a_start_marks_a_kept_canvas_dirty_again() {
    let src = "canvas pad 16x16\nvar seen: u8 = 9\nscene A {\n  fill(pad, 2)\n  wait 2\n  goto B\n}\nscene B {\n  seen = ink_at(pad, 5, 5)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 5);
    let got: Vec<(String, u16, i64)> = r
        .iter()
        .map(|x| (x.scene.clone(), pad(x, "pad").dirty, var(x, "seen")))
        .collect();
    let want: Vec<(String, u16, i64)> = [
        ("A", 0, 9),
        ("A", 0, 9),
        ("B", 4, 9),
        ("B", 0, 2),
        ("B", 0, 2),
    ]
    .map(|(s, d, v)| (s.to_owned(), d, v))
    .into();
    assert_eq!(got, want);
}

/// The seamless start of the same scene (decided at rv263's fix: the
/// budget wins): the start marks all 192, the trickle first runs in B's
/// first tick, behind the blit that tick's exempt group holds, and then
/// takes the room each tick leaves, so `pad.pending` stays true until the
/// last tile lands; the run never stops on a tear.
#[test]
fn rv263_seamless_goto_trickles_the_canvas_from_the_first_tick() {
    let src = "canvas pad 128x96\nscene A {\n  wait 1\n  goto B seamless\n}\nscene B {\n  blit(pad, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 40);
    let d: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    let b = r.iter().position(|x| x.scene == "B").expect("B starts");
    assert_eq!(d[b], 192, "{:?}", dirty_by_tick(&r));
    assert!(d[b..].windows(2).all(|w| w[1] <= w[0]), "{d:?}");
    assert_eq!(d.last(), Some(&0), "{d:?}");
}

/// The seamless start with no blit and no map: B's first tick's group
/// holds nothing else, so the trickle takes 7 tiles a tick (⌊(170 − 8) ÷
/// 21⌋) from the first tick on.
#[test]
fn rv263_seamless_goto_unblitted_canvas() {
    let src = "canvas pad 128x96\nvar k: u8 = 0\nscene A {\n  wait 1\n  goto B seamless\n}\nscene B {\n  k = ink_at(pad, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 6);
    let got = dirty_by_tick(&r);
    let want: Vec<(String, u16)> = [
        ("A", 0),
        ("B", 192),
        ("B", 185),
        ("B", 178),
        ("B", 171),
        ("B", 164),
    ]
    .map(|(s, d)| (s.to_owned(), d))
    .into();
    assert_eq!(got, want);
}

/// Control: the seamless start with a small blit, 4 tiles, which fit
/// beside the blit's 2 entries in B's first tick.
#[test]
fn rv263_seamless_goto_small_canvas() {
    let src = "canvas pad 16x16\nscene A {\n  wait 1\n  goto B seamless\n}\nscene B {\n  blit(pad, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 5);
    let got = dirty_by_tick(&r);
    let want: Vec<(String, u16)> = [("A", 0), ("B", 4), ("B", 0), ("B", 0), ("B", 0)]
        .map(|(s, d)| (s.to_owned(), d))
        .into();
    assert_eq!(got, want);
}

/// `c.pending` reads true in the scene's start (Revision 1620).
#[test]
fn rv263_pending_reads_true_in_the_scenes_start() {
    let src = "canvas pad 16x16\nvar p: bool = false\nvar q: bool = true\nscene S {\n  p = pad.pending\n  wait 1\n  q = pad.pending\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 2);
    let last = r.last().expect("records");
    assert_eq!((var(last, "p"), var(last, "q")), (1, 0));
}

/// Two `saved` canvases of one size whose save tags collide (FNV-1a
/// folded to 16 bits: `caey:canvas16x16` and `calm:canvas16x16` are both
/// 0x33CF). The checker accepted the program (D-SAVED-TAG-CLASH covered
/// vars only), and the restore gave `calm` the record of `caey`; refused
/// now (review rv263 F3), so neither executor runs it. The same program
/// with `calm` renamed runs and restores each its own.
#[test]
fn rv263_two_saved_canvases_whose_tags_collide_are_refused() {
    let a = canvas::Canvas {
        asset: ldh_ir::ast::AssetId(0),
        cols: 2,
        rows: 2,
        saved: true,
        scene: None,
    };
    assert_eq!(canvas::save_tag("caey", &a), canvas::save_tag("calm", &a));
    let src = |second: &str| {
        format!(
            "{GAME}canvas caey 16x16 saved\ncanvas {second} 16x16 saved\nvar seen: u8 = 9\nscene S {{\n  plot({second}, 3, 3, 2)\n  save(0)\n  fill({second}, 0)\n  wait 1\n  restore(0)\n  seen = ink_at({second}, 3, 3)\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    crate::support::not_run(&parse_clean("t.ldh", &src("calm")), "D-SAVED-TAG-CLASH");
    let r = records(&src("pen"), 2);
    assert_eq!(var(&r[1], "seen"), 2);
}

/// The trickle shares the room across the scene's canvases in
/// declaration order, the first taking all 7 before the second any.
#[test]
fn rv263_the_trickle_takes_canvases_in_declaration_order() {
    let src = "canvas one 16x16\ncanvas two 16x16\nscene S {\n  blit(one, 0, 0)\n  blit(two, 4, 0)\n  wait 1\n  fill(two, 1)\n  fill(one, 1)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 3);
    let got: Vec<(u16, u16)> = r
        .iter()
        .map(|x| (pad(x, "one").dirty, pad(x, "two").dirty))
        .collect();
    // 8 dirty, 7 room: all 4 of `one`, then 3 of `two`.
    assert_eq!(got, [(0, 0), (0, 1), (0, 0)]);
}

/// The trickle starts after the last tile it queued and wraps (Revision
/// 1620): with room 7 a tick, tiles 0..7 go, then tile 0 is redrawn; the
/// next tick takes 7.. first, and tile 0 only after the wrap.
#[test]
fn rv263_the_trickle_cursor_wraps() {
    // 128x96: 192 tiles. Fill marks all; first tick queues 0..=6; then
    // dirtying tile 0 again leaves 186 dirty; next tick queues 7..=13.
    let src = "canvas pad 128x96\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  fill(pad, 1)\n  wait 1\n  plot(pad, 0, 0, 0)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 4);
    let d: Vec<u16> = r.iter().map(|x| pad(x, "pad").dirty).collect();
    assert_eq!(d, [0, 185, 179, 172]);
}

/// A `goto` in a cut body: the new scene's own canvas is ink 0 and lands.
#[test]
fn rv263_a_goto_in_a_cut_body_lands_the_new_scenes_canvas() {
    let src = "canvas pad 16x16\nvar seen: u8 = 9\nscene A {\n  wait 1\n  cut { goto B }\n}\nscene B {\n  blit(pad, 0, 0)\n  fill(pad, 2)\n  seen = ink_at(pad, 1, 1)\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 6);
    let last = r.last().expect("records");
    assert_eq!((var(last, "seen"), pad(last, "pad").dirty), (2, 0));
}

/// Std.draw's tasks on a canvas: a long line at rate 4 finishes, a block
/// fills its rows, a flood fills a boxed region and nothing outside.
#[test]
fn rv263_std_draw_tasks_draw_on_a_canvas() {
    let src = "use std.draw\ncanvas pad 64x64\nvar a: u8 = 9\nvar b: u8 = 9\nvar c: u8 = 9\nvar d: u8 = 9\nvar e: u8 = 9\nscene S {\n  blit(pad, 0, 0)\n  await draw.line(pad, 0, 0, 63, 40, 1, 4)\n  a = ink_at(pad, 63, 40)\n  draw.box(pad, 10, 10, 30, 30, 3)\n  await draw.flood(pad, 20, 20, 2, 4)\n  b = ink_at(pad, 29, 29)\n  c = ink_at(pad, 31, 31)\n  await draw.block(pad, 40, 50, 63, 63, 3, 2)\n  d = ink_at(pad, 63, 63)\n  await draw.circle(pad, 50, 20, 10, 2)\n  e = ink_at(pad, 60, 20)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 200);
    let last = r.last().expect("records");
    let got = ["a", "b", "c", "d", "e"].map(|v| var(last, v));
    assert_eq!(got, [1, 2, 0, 3, 2]);
}

/// `draw.flood` from a pixel already the ink returns at once.
#[test]
fn rv263_std_draw_flood_of_the_same_ink_does_nothing() {
    let src = "use std.draw\ncanvas pad 16x16\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  await draw.flood(pad, 3, 3, 0, 2)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 3);
    assert_eq!(pad(r.last().expect("records"), "pad").dirty, 0);
}

/// A whole-canvas flood on the largest canvas within the 32-seed ring.
#[test]
fn rv263_std_draw_flood_fills_a_large_empty_canvas() {
    let src = "use std.draw\ncanvas pad 160x96\nvar a: u8 = 9\nvar b: u8 = 9\nscene S {\n  blit(pad, 0, 0)\n  await draw.flood(pad, 100, 50, 1, 8)\n  a = ink_at(pad, 0, 0)\n  b = ink_at(pad, 159, 95)\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 60);
    let last = r.last().expect("records");
    assert_eq!((var(last, "a"), var(last, "b")), (1, 1));
}

fn scenes(n: usize, canvas: bool) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\n");
    if canvas {
        s.push_str("canvas pad 16x16\n");
    }
    s.push_str("var g: u8 = 0\nproc shared() {\n");
    for i in 0..n {
        s.push_str(&format!("  g += {}\n", i % 7));
    }
    s.push_str("}\n");
    for i in 0..n {
        s.push_str(&format!(
            "scene S{i} {{\n  shared()\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("start S0\n");
    s
}

/// The statements and expressions ldh-ir's canvas naming walks over `n`
/// scenes, each calling one proc of `n` statements, beside one canvas.
fn naming_visits(n: usize) -> usize {
    let files = parse_clean("t.ldh", &scenes(n, true));
    let checked = check(&files);
    let p = checked.runnable().expect("typed");
    canvas::canvases(p).naming.visited()
}

/// rv263 F4 (rv262 F1's shape): ldh-ir canvas.rs ▸ Naming walked each
/// scene's reach separately, a shared callable once per scene. Doubling
/// both the scenes and the shared code doubles the walk, structurally
/// (the timing probe this was is a warm count now); a walk per scene
/// quadrupled it.
#[test]
fn rv263_naming_walks_shared_code_once_per_scene() {
    let (small, big) = (naming_visits(60), naming_visits(120));
    assert!(big <= small * 5 / 2, "{small} then {big}");
}

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[]))
}

/// A `seamless` start of a scene with a screen-sized map (drawn over three
/// ticks, an exempt group) and a canvas it names: the trickle in the
/// ticks after the first queues tiles behind the map draw's backlog.
#[test]
fn rv263_seamless_scene_with_a_map_and_a_canvas_runs() {
    let row = ".".repeat(16);
    let rows = vec![row; 18].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\nmap m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\ncanvas pad 128x96\nvar k: u8 = 0\nscene A {{\n  wait 1\n  goto B seamless\n}}\nscene B {{\n  map m\n  k = ink_at(pad, 0, 0)\n  wait 20\n}}\nstart A\n"
    );
    let r = outcome(&src, 8);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// Control for the above: the same with no canvas runs.
#[test]
fn rv263_seamless_scene_with_a_map_and_no_canvas_runs() {
    let row = ".".repeat(16);
    let rows = vec![row; 18].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\nmap m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\nscene A {{\n  wait 1\n  goto B seamless\n}}\nscene B {{\n  map m\n  wait 20\n}}\nstart A\n"
    );
    let r = outcome(&src, 8);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// The trickle behind a backlog an `allow tear { }` block left (review
/// rv263 F1): its room was B - H less the open group alone, so its group
/// started behind the backlog and the drain stopped inside it as an
/// UnallowedTear. The room counts the entries still waiting now.
#[test]
fn rv263_a_trickle_behind_an_allowed_tear_backlog_runs() {
    let src = "game G { target: dmg, edition: 1 }\npicture full 160x144 from \"full.png\"\ncanvas pad 16x16\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  allow tear { blit(full, 0, 0) }\n  fill(pad, 1)\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 6);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// Control for rv263_seamless_goto_trickles_the_canvas_from_the_first_tick,
/// which stopped as an UnallowedTear before F1: a picture of the canvas's
/// size blitted in the same place.
#[test]
fn rv263_seamless_goto_picture_blit_control() {
    let src = "game G { target: dmg, edition: 1 }\npicture pic 128x96 from \"p.png\"\nscene A {\n  wait 1\n  goto B seamless\n}\nscene B {\n  blit(pic, 0, 0)\n  loop { yield }\n}\nstart A\n";
    let r = outcome(src, 8);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// As rv263_a_trickle_behind_an_allowed_tear_backlog_runs, with a backlog
/// of 105 (a 128x96 picture's 12 entries of 21 behind H: the first drain
/// applies 8 + 7 x 21). Before F1 the next tick's trickle took 4 tiles,
/// whose group the drain started and stopped inside. Now its room is 170
/// - 8 - 105 = 57, two tiles of 21, and the last two land the tick after.
#[test]
fn rv263_a_trickle_behind_a_105_backlog_runs() {
    let src = "game G { target: dmg, edition: 1 }\npicture pic 128x96 from \"p.png\"\ncanvas pad 16x16\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  allow tear { blit(pic, 0, 0) }\n  fill(pad, 1)\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 6);
    let d: Vec<u16> = r
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|x| pad(x, "pad").dirty)
        .collect();
    assert_eq!(d, [0, 4, 2, 0, 0, 0]);
}

/// Control: the same without the canvas drawing runs.
#[test]
fn rv263_a_105_backlog_without_drawing_runs() {
    let src = "game G { target: dmg, edition: 1 }\npicture pic 128x96 from \"p.png\"\ncanvas pad 16x16\nscene S {\n  blit(pad, 0, 0)\n  wait 1\n  allow tear { blit(pic, 0, 0) }\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 6);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// 04 Revision 1620: "`c.pending` reads true in the scene's start until
/// that first tick's phase 6", here for a scene a plain `goto` starts.
#[test]
fn rv263_pending_reads_true_in_a_goto_scenes_start() {
    let src = "canvas pad 16x16\nvar p: bool = false\nscene A {\n  wait 1\n  goto B\n}\nscene B {\n  p = pad.pending\n  loop { yield }\n}\nstart A\n";
    let r = records(src, 4);
    assert_eq!(var(r.last().expect("records"), "p"), 1);
}

/// CRC-16/CCITT-FALSE's catalog check value.
#[test]
fn rv263_sum_is_ccitt_false() {
    assert_eq!(canvas::sum(b"123456789"), 0x29B1);
}

/// A `cut` body that ends while another scene's canvas (one the scene does
/// not name) is dirty leaves its marks; the scene's own lands.
#[test]
fn rv263_a_cut_lands_only_the_scenes_canvases() {
    let src = format!(
        "{GAME}canvas mine 16x16\ncanvas other 16x16 saved\nscene S {{\n  blit(mine, 0, 0)\n  save(0)\n  wait 1\n  restore(0)\n  cut {{ fill(mine, 2) }}\n  loop {{ yield }}\n}}\nscene T {{\n  fill(other, 1)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 4);
    let last = r.last().expect("records");
    assert_eq!((pad(last, "mine").dirty, pad(last, "other").dirty), (0, 4));
}

/// Review rv263 F5: a saved canvas (1,984 bytes) beside a saved var (200)
/// under `save_slots: 4` (2,044 a slot). D-CANVAS-SIZE counted the canvas
/// alone and D-SAVE-SLOTS the vars alone, so the checker accepted it and
/// `save` stopped Unsupported; D-SAVE-SLOTS now counts both (04 Revision
/// 1710), so the checker refuses it and the interpreter never runs it.
#[test]
fn rv263_a_saved_canvas_beside_saved_vars_past_a_slot_is_refused() {
    let src = "game G { target: dmg, edition: 1, sram: 8192, save_slots: 4 }\ncanvas pad 248x32 saved\nvar big: u8[200] saved\nscene S {\n  save(0)\n  loop { yield }\n}\nstart S\n";
    crate::support::not_run(&parse_clean("t.ldh", src), "D-SAVE-SLOTS");
}
