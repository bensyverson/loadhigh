//! Review rv187's probes of raster bands on the ROM (commit 2f3ec063).
//!
//! raster_rom.rs compares one frame after each of four sampled ticks. These
//! probes run the ROM from power-on with gbcli's raster timeline and hold
//! every whole frame it draws to two things: no scroll register changes
//! while a line is drawn, and the frame's (SCX, SCY) per line is the
//! picture the interpreter shows after some tick (a lag frame repeats the
//! last). The first frame after the LCD turns on is skipped: the hardware
//! draws it blank.

use gbcli_protocol::{Op, PpuModeView, ReadArgs, RunArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::Serve;
use ldh_oracle::gbcli::{Plan, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

type Picture = (Vec<u8>, Vec<u8>);

/// The interpreter's picture after each of `0..n` ticks, index 0 the
/// screen before the first tick's frame (every line at scroll 0).
fn interp_pictures(checked: &ldh_check::Checked<'_>, n: u32) -> Vec<Picture> {
    let mut interp = ldh_interp::Interp::new(checked).unwrap();
    let mut out = vec![(vec![0; 144], vec![0; 144])];
    for _ in 0..n {
        interp.tick(&[]).unwrap();
        let bands = interp.bands();
        let camera = interp.record().camera;
        let (cx, cy) = ((camera.x >> 8) as u8, (camera.y >> 8) as u8);
        let xs = (0..144).map(|l| bands.scroll_x[l].unwrap_or(cx)).collect();
        let ys = (0..144).map(|l| bands.scroll_y[l].unwrap_or(cy)).collect();
        out.push((xs, ys));
    }
    out
}

/// What is wrong with the frames the ROM draws over `frames` frames from
/// power-on; None without gbcli.
fn every_frame(name: &str, source: &str, frames: u32) -> Option<Vec<String>> {
    every_frame_with(name, source, frames, &[])
}

fn every_frame_with(
    name: &str,
    source: &str,
    frames: u32,
    art: &[ldh_ir::lir::SheetArt],
) -> Option<Vec<String>> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_art(&checked, art).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("rv187", name);
    let rom = build(&bin, &work, name, &asm)?;
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let body = serve
        .call(Op::Run(RunArgs {
            frames: Some(frames.into()),
            raster: true,
            ..RunArgs::default()
        }))
        .unwrap();
    let made = body.raster.expect("a raster timeline");
    let mut bad = Vec::new();
    let mut now: [Option<u8>; 2] = [None, None];
    let mut off_frames = std::collections::HashSet::new();
    for r in &made.rows {
        if r.line.is_none() {
            off_frames.insert(r.frame);
        }
        for w in &r.writes {
            let i = match w.reg.as_str() {
                "rSCX" => 0,
                "rSCY" => 1,
                _ => continue,
            };
            if w.mode == Some(PpuModeView::Drawing) && now[i].is_some_and(|v| v != w.value) {
                bad.push(format!(
                    "frame {}: {} = {} written by ${:04X} while line {:?} was drawn",
                    r.frame, w.reg, w.value, w.pc, r.line
                ));
            }
            now[i] = Some(w.value);
        }
    }
    let pics = interp_pictures(&checked, frames + 20);
    let mut first = true;
    let mut compared = 0u32;
    for f in &made.drawn {
        if f.first_line != 0 || f.scx.len() != 144 {
            continue;
        }
        if first || off_frames.contains(&(f.frame.wrapping_sub(1))) {
            first = false;
            continue;
        }
        compared += 1;
        let got = (f.scx.clone(), f.scy.clone());
        if !pics.contains(&got) {
            // The nearest picture, by lines that differ.
            let (k, d) = pics
                .iter()
                .enumerate()
                .map(|(k, p)| {
                    let d: Vec<usize> = (0..144)
                        .filter(|&l| p.0[l] != got.0[l] || p.1[l] != got.1[l])
                        .collect();
                    (k, d)
                })
                .min_by_key(|(_, d)| d.len())
                .unwrap();
            let show: Vec<String> = d
                .iter()
                .take(8)
                .map(|&l| {
                    format!(
                        "line {l}: ROM ({}, {}) interp ({}, {})",
                        got.0[l], got.1[l], pics[k].0[l], pics[k].1[l]
                    )
                })
                .collect();
            bad.push(format!(
                "frame {}: no tick's picture; nearest is after tick {} ({} lines differ: {})",
                f.frame,
                k,
                d.len(),
                show.join("; ")
            ));
        }
    }
    if compared * 2 < frames {
        bad.push(format!("only {compared} whole frames compared of {frames}"));
    }
    eprintln!("{name}: {compared} frames compared");
    Some(bad)
}

fn frames_agree(name: &str, source: &str, frames: u32) {
    must_agree(name, source, &ticks(60));
    if let Some(bad) = every_frame(name, source, frames) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

const HEAD: &str = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var sky: u8 = 0
"#;

fn one_scene(bands: &str, setting: &str) -> String {
    format!(
        "{HEAD}{bands}\nscene Main {{\n{setting}\n  text \"BANDS\" at (2, 2) on bg\n  loop {{\n    t +%= 1\n    if t & 7 == 0 {{ sky +%= 3 }}\n    yield\n  }}\n}}\nstart Main\n"
    )
}

/// The author's first case, held to every frame rather than four.
#[test]
fn rv187_every_frame_of_x_by_line_agrees() {
    let src = one_scene(
        "raster water scroll.x {\n  lines 0..16: 0\n  lines 16..48: sky\n  lines 96..144: WAVE[(line +% t) & 31]\n}",
        "  raster water",
    );
    frames_agree("rv187x", &src, 60);
}

/// One-line stretches of every kind, side by side: a band at line 0 of
/// one line, a stretch starting at line 1 (LYC 0, which LY reads during
/// line 153), two-line stretches by line, adjacent kinds on each axis,
/// and a one-line stretch at line 143.
#[test]
fn rv187_one_and_two_line_stretches_agree() {
    let src = one_scene(
        "raster a scroll.x {\n  lines 0..1: 5\n  lines 1..2: sky\n  lines 2..4: WAVE[(line +% t) & 31]\n  lines 4..5: t\n  lines 5..7: WAVE[line & 31]\n  lines 7..8: 9\n  lines 8..9: 10\n  lines 9..10: 11\n  lines 140..142: WAVE[(line +% t) & 31]\n  lines 143..144: t\n}\nraster b scroll.y {\n  lines 1..3: WAVE[(line +% t) & 31]\n  lines 3..4: sky\n  lines 4..6: WAVE[(line +% sky) & 31]\n  lines 6..9: t\n  lines 141..143: WAVE[line & 31]\n  lines 143..144: 7\n}",
        "  raster a\n  raster b",
    );
    frames_agree("rv187short", &src, 60);
}

/// A band that reads an element of a `var` array that changes: the fill's
/// snapshots must see the element change.
#[test]
fn rv187_a_band_reading_a_var_array_refills() {
    let src = r#"game Bands { target: dmg, edition: 1 }
var road: u8[4] = [0, 0, 0, 0]
var t: u8 = 0
raster a scroll.x {
  lines 8..40: road[2]
  lines 40..80: road[line & 3]
}
scene Main {
  raster a
  text "B" at (2, 2) on bg
  loop {
    t +%= 1
    road[2] = t
    road[1] = t +% 7
    yield
  }
}
start Main
"#;
    frames_agree("rv187arr", src, 40);
}

/// A band that reads a record `var`'s field and a `var` read through a
/// `fn` call.
#[test]
fn rv187_a_band_reading_a_record_field_refills() {
    let src = r#"game Bands { target: dmg, edition: 1 }
record P { a: u8, b: u8 }
var p: P = P(a: 0, b: 0)
var t: u8 = 0
fn shift(n: u8) -> u8 { return n +% t }
raster a scroll.x {
  lines 8..40: p.b
  lines 40..80: shift(3)
}
scene Main {
  raster a
  text "B" at (2, 2) on bg
  loop {
    t +%= 1
    p.b = t +% 9
    yield
  }
}
start Main
"#;
    frames_agree("rv187rec", src, 40);
}

/// A seamless goto between two scenes whose schedules differ, with a fill
/// long enough that the goto's tick overruns its frame: the lag frame must
/// show the last frame again, not the new scene's schedule over the old
/// scene's pages.
#[test]
#[ignore = "red probe: review rv187 F1, a lag frame after a seamless scene start shows the new schedule over the old pages"]
fn rv187_a_lag_frame_after_a_seamless_goto_shows_the_last_frame() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {
  lines 0..72: WAVE[(line +% t) & 31] +% 40
  lines 72..144: 100
}
raster b scroll.x {
  lines 0..144: WAVE[((line +% t) & 31) ^ (WAVE[(line +% 3) & 31] & 31)] +% WAVE[(line +% t +% 9) & 31]
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B seamless
}
scene B {
  raster b
  text "B" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto A seamless
}
start A
"#;
    frames_agree("rv187seam", src, 80);
}

/// raster_rom.rs's scenes case (goto with a cut between three scenes),
/// with an overrunning tick before each goto, held to every frame.
#[test]
fn rv187_every_frame_across_cut_gotos_agrees() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster water scroll.x {
  lines 96..144: WAVE[(line +% t) & 31]
}
raster road scroll.x {
  lines 0..16: 9
  lines 48..144: WAVE[line & 31]
}
raster hills scroll.y {
  lines 32..64: t
}
scene A {
  raster water
  text "A" at (1, 1) on bg
  repeat 6 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B
}
scene B {
  raster road
  raster hills
  text "B" at (1, 1) on bg
  repeat 6 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto C
}
scene C {
  text "C" at (1, 1) on bg
  repeat 12 { t +%= 1; yield }
  goto A
}
start A
"#;
    frames_agree("rv187cuts", src, 120);
}

/// raster_rom.rs's camera case, whose ticks overrun every fourth frame,
/// held to every frame.
#[test]
fn rv187_every_frame_with_a_camera_and_lag_frames_agrees() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster curve scroll.x {
  lines 40..100: WAVE[(line +% t) & 31]
}
raster hills scroll.y {
  lines 0..24: 7
  lines 72..120: WAVE[line & 31] +% t
}
scene Room {
  raster curve
  raster hills
  loop {
    camera.x += 3
    camera.y += 1
    t +%= 1
    if t & 3 == 0 {
      i = 0
      while i < 900 max 1000 { i += 1 }
    }
    yield
  }
}
start Room
"#;
    frames_agree("rv187cam", src, 90);
}

/// A program with a `hud` in one scene and a band in another: the
/// lowering refuses only a scene with both (settings.rs), so the program
/// lowers, and ldh-gb then refuses it as malformed LIR, which `ldh build`
/// reports as a compiler defect.
#[test]
#[ignore = "red probe: review rv187 F4, a hud in one scene and a band in another is refused as malformed LIR"]
fn rv187_a_hud_scene_beside_a_band_scene_builds() {
    let src = r#"game HudBand { target: dmg, edition: 1 }
var t: u8 = 0
raster sky scroll.x {
  lines 16..32: t
}
scene A {
  hud top 1
  text "A" at (0, 0) on fixed
  repeat 4 { t +%= 1; yield }
  goto B
}
scene B {
  raster sky
  loop { t +%= 1; yield }
}
start A
"#;
    let parses = vec![ldh_syntax::check("hudband.ldh", src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let emitted = ldh_gb::emit(&lir);
    assert!(emitted.is_ok(), "{:?}", emitted.err());
}

/// One- and two-line stretches of both kinds side by side, under ten
/// objects on the same lines (mode 3 at its longest) and a main loop
/// that never sleeps: no entry may miss its line's HBlank.
#[test]
fn rv187_short_stretches_under_ten_objects_land_in_hblank() {
    let src = r#"game Busy { target: dmg, edition: 1 }
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {
  lines 16..17: t
  lines 17..19: WAVE[(line +% t) & 31]
  lines 19..20: 3
  lines 20..21: 4
  lines 21..23: WAVE[line & 31]
  lines 23..24: t
}
raster b scroll.y {
  lines 17..18: 2
  lines 18..20: WAVE[(line +% t) & 31]
  lines 20..21: t
  lines 22..24: WAVE[line & 31]
}
actor Ball 8x8 sprite ball {}
pool balls: Ball[10]
scene Main {
  raster a
  raster b
  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 16)) in balls }
  loop {
    t +%= 1
    i = 0
    while i < 3000 max 4000 { i += 1 }
    yield
  }
}
start Main
"#;
    let art = vec![ldh_ir::lir::SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }];
    if let Some(bad) = every_frame_with("rv187busy", src, 90, &art) {
        assert!(bad.is_empty(), "rv187busy:\n{}", bad.join("\n"));
    }
}

/// Bands that read built-ins the checker allows in a band (`ticks`, the
/// camera), which the fill must refill every tick.
#[test]
fn rv187_bands_reading_ticks_and_the_camera_agree() {
    let src = r#"game B { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
raster a scroll.x {
  lines 0..8: (ticks & 255) as u8
  lines 16..24: camera.x as u8
  lines 24..60: WAVE[(line +% ((ticks & 255) as u8)) & 31]
}
scene Main {
  raster a
  loop { t +%= 1; camera.x += 2; yield }
}
start Main
"#;
    frames_agree("rv187builtin", src, 60);
}

/// A band that reads `loading` across a seamless change: the interpreter
/// moves the change on in phase 6, the ROM at the next tick's start
/// (seamless.asm), so a fill in phase 6 may read a different `loading`.
#[test]
fn rv187_a_band_reading_loading_agrees() {
    let src = r#"game B { target: dmg, edition: 1 }
var t: u8 = 0
raster a scroll.x {
  lines 0..144: if loading { 40 } else { 4 }
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto C seamless
}
scene C {
  raster a
  text "C" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto A seamless
}
start A
"#;
    frames_agree("rv187loading", src, 80);
}

/// raster_rom.rs's comparison at exact ticks, copied (it is private there).
/// What `source`'s ROM draws on the first whole frame after tick `k`'s
/// boundary, per line (SCX, SCY), against the interpreter's bands after
/// `k` ticks; and the scroll writes that landed in mode 3. None without
/// gbcli.
fn exact_lines_differ(name: &str, source: &str, samples: &[u32]) -> Option<Vec<String>> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let mut differ = Vec::new();
    for &k in samples {
        let work = workdir("rv187-exact", &format!("{name}-{k}"));
        let rom = build(&bin, &work, name, &asm)?;
        let layout = ldh_lower::layout_map(&lir);
        let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
        let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
        let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
        let input = Input {
            ticks: k,
            keys: Vec::new(),
            pokes: Vec::new(),
        };
        run_rom(&mut serve, &plan, &input).unwrap();
        // The ticks the ROM has run at the stop (a layout with `$display`
        // runs one boundary past the input's): the next whole frame shows
        // the bands the last of them filled.
        let ran = serve
            .call(Op::Read(ReadArgs {
                reads: vec!["u8[wTicks]".into()],
                since: None,
                allow_uninit: false,
            }))
            .unwrap()
            .reads
            .unwrap()[0]
            .value
            .expect("wTicks") as u32;
        let body = serve
            .call(Op::Run(RunArgs {
                frames: Some(3),
                raster: true,
                ..RunArgs::default()
            }))
            .unwrap();
        let made = body.raster.expect("a raster timeline");
        // A write that changes SCX or SCY while a line is drawn; the
        // vector's write at an entry stores the SCX in effect, so it
        // changes nothing wherever it lands.
        let mut now: [Option<u8>; 2] = [None, None];
        for r in &made.rows {
            for w in &r.writes {
                let i = match w.reg.as_str() {
                    "rSCX" => 0,
                    "rSCY" => 1,
                    _ => continue,
                };
                if w.mode == Some(PpuModeView::Drawing) && now[i].is_some_and(|v| v != w.value) {
                    differ.push(format!(
                        "after tick {k}: {} = {} written by ${:04X} while line {:?} was drawn",
                        w.reg, w.value, w.pc, r.line
                    ));
                }
                now[i] = Some(w.value);
            }
        }
        let frame = made
            .drawn
            .iter()
            .find(|f| f.first_line == 0 && f.scx.len() == 144)
            .expect("a whole frame drawn");
        let mut interp = ldh_interp::Interp::new(&checked).unwrap();
        for _ in 0..ran {
            interp.tick(&[]).unwrap();
        }
        let bands = interp.bands();
        // The camera's whole pixels' low byte, what a line no band names
        // shows (0 without a camera).
        let camera = interp.record().camera;
        let (cx, cy) = ((camera.x >> 8) as u8, (camera.y >> 8) as u8);
        for line in 0..144 {
            let want = (
                bands.scroll_x[line].unwrap_or(cx),
                bands.scroll_y[line].unwrap_or(cy),
            );
            let got = (frame.scx[line], frame.scy[line]);
            if got != want {
                differ.push(format!(
                    "after tick {k}, line {line}: ROM (SCX, SCY) {got:?}, interpreter {want:?}"
                ));
            }
        }
    }
    Some(differ)
}

/// A band that reads `loading`, compared at exact ticks around each
/// seamless change (the goto runs in tick 5, 10, ...).
#[test]
#[ignore = "red probe: review rv187 F2, a band reading `loading` shows it a tick late"]
fn rv187_a_band_reading_loading_agrees_at_each_tick() {
    let src = r#"game B { target: dmg, edition: 1 }
var t: u8 = 0
raster a scroll.x {
  lines 0..144: if loading { 40 } else { 4 }
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto C seamless
}
scene C {
  raster a
  text "C" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto A seamless
}
start A
"#;
    if let Some(d) = exact_lines_differ("rv187loadx", src, &[4, 5, 6, 7, 8, 9, 10, 11, 12]) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
