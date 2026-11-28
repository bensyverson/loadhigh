//! Raster bands on the ROM (leaf wjjtq3; 04 §7 ▸ Raster bands, 06 ▸
//! Interrupts ▸ STAT handler): the state agrees tick by tick, and what the
//! screen shows agrees line by line. The trace carries no scroll register,
//! so each case also runs the ROM a few frames with gbcli's raster
//! timeline and compares the SCX and SCY each line was drawn with against
//! the interpreter's bands after the same ticks (a band's value where one
//! names the line, else the camera's scroll, 0 here), and counts the
//! scroll writes that landed while a line was being drawn, which must be
//! none.

use gbcli_protocol::{Op, PpuModeView, ReadArgs, RunArgs};
use ldh_ir::Input;
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// The ticks each case runs before the screen is read, at each of which
/// a frame's lines are compared.
const SAMPLES: [u32; 4] = [3, 9, 17, 40];

/// What `source`'s ROM draws in the frame the last tick before boundary
/// `k`'s stop published, per line (SCX, SCY), against the interpreter's
/// bands after that tick; and the scroll writes that landed in mode 3.
/// None without gbcli.
pub(crate) fn lines_differ(name: &str, source: &str, samples: &[u32]) -> Option<Vec<String>> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let mut differ = Vec::new();
    for &k in samples {
        let work = workdir("raster-rom", &format!("{name}-{k}"));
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
        // runs one boundary past the input's), and the line it stopped
        // in. The frame the last of them published is taken by the next
        // VBlank, so it is drawn from the first line 0 after that: the
        // next whole frame when the stop is in lines 0 to 143 with line 0
        // drawn or drawing, the one after when the stop is past line
        // 144's take: in VBlank (a short tick ends there; review rv187's
        // F2 was this probe reading the frame before), or in line 0's
        // object scan, where the frame gbcli counts whole from line 0 is
        // the take's before the stop (a goto's long tick ends there once
        // step 4.5's jumps shortened it; leaf VTEF3Z).
        let read = |serve: &mut Serve, what: &str| {
            serve
                .call(Op::Read(ReadArgs {
                    reads: vec![what.into()],
                    since: None,
                    allow_uninit: false,
                }))
                .map(|b| b.reads.unwrap()[0].value)
        };
        let ran = read(&mut serve, "u8[wTicks]").unwrap().expect("wTicks") as u32;
        // STAT's mode 1, which covers line 153, where LY already reads 0,
        // or line 0's mode 2. gbcli refuses STAT late in a mode 3 (SameBoy
        // batches it), which is a line drawn, not VBlank.
        let stat = read(&mut serve, "u8[$FF41]").ok().flatten();
        let ly = read(&mut serve, "u8[$FF44]").ok().flatten();
        let past_take = stat.is_some_and(|stat| stat & 3 == 1)
            || (ly == Some(0) && stat.is_some_and(|stat| stat & 3 == 2));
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
            .filter(|f| f.first_line == 0 && f.scx.len() == 144)
            .nth(usize::from(past_take))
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

/// The trace agrees over 60 ticks, the lines agree at each of `samples`,
/// and every whole frame of the first 90 shows some tick's picture
/// (rv187_probes.rs ▸ every_frame), which covers the ticks the samples
/// leave out: scene changes and lag frames among them.
pub(crate) fn agrees_at(name: &str, source: &str, samples: &[u32]) {
    must_agree(name, source, &ticks(60));
    if let Some(differ) = lines_differ(name, source, samples) {
        assert!(differ.is_empty(), "{name}:\n{}", differ.join("\n"));
    }
    if let Some(bad) = crate::rv187_probes::every_frame(&format!("{name}-frames"), source, 90) {
        assert!(bad.is_empty(), "{name}, every frame:\n{}", bad.join("\n"));
    }
}

fn agrees(name: &str, source: &str) {
    agrees_at(name, source, &SAMPLES);
}

/// A program with one scene and the given bands and per-tick updates.
fn program(bands: &str, setting: &str) -> String {
    format!(
        r#"game Bands {{ target: dmg, edition: 1 }}
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
let HILL: u8[16] = [0, 3, 6, 9, 12, 15, 18, 21, 24, 21, 18, 15, 12, 9, 6, 3]
var t: u8 = 0
var sky: u8 = 0
{bands}
scene Main {{
{setting}
  text "BANDS" at (2, 2) on bg
  loop {{
    t +%= 1
    if t & 7 == 0 {{ sky +%= 3 }}
    yield
  }}
}}
start Main
"#
    )
}

/// The title's water from fixtures/parse/s4/raster.ldh, and a fixed sky above
/// it: scroll.x by line, fixed stretches, and lines no band names.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_scroll_x_by_line_and_fixed_stretches_agree() {
    let src = program(
        "raster water scroll.x {\n  lines 0..16: 0\n  lines 16..48: sky\n  lines 96..144: WAVE[(line +% t) & 31]\n}",
        "  raster water",
    );
    agrees("bandx", &src);
}

/// scroll.y alone, by line and fixed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_scroll_y_by_line_agrees() {
    let src = program(
        "raster hills scroll.y {\n  lines 8..40: sky\n  lines 40..120: HILL[line & 15] +% t\n}",
        "  raster hills",
    );
    agrees("bandy", &src);
}

/// A scroll.x band and a scroll.y band over the same lines, and over
/// lines where only one moves: every kind of stretch in one schedule.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_both_axes_by_line_agree() {
    let src = program(
        "raster curve scroll.x {\n  lines 16..48: sky\n  lines 48..144: WAVE[(line +% t) & 31]\n}\nraster hills scroll.y {\n  lines 32..64: t\n  lines 64..128: HILL[(line >> 2) & 15]\n}",
        "  raster curve\n  raster hills",
    );
    agrees("bandxy", &src);
}

/// Two bands on one target whose lines do not overlap (question 70).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_two_bands_on_one_target_agree() {
    let src = program(
        "raster top scroll.x {\n  lines 0..40: WAVE[line & 31]\n}\nraster bottom scroll.x {\n  lines 100..144: sky\n}",
        "  raster top\n  raster bottom",
    );
    agrees("bandtwo", &src);
}

/// The both-by-line stretch's second write (05-kernel-racer.md ▸ Two
/// bands in one scene, item 4; 06 ▸ Interrupts, Revision 958): with ten
/// objects on the measured lines and a main loop that never halts (each
/// tick busy-waits past its frame), every SCY write of RasterLineXY must
/// land before the next line's drawing starts. Prints each write's worst
/// ticks into its line and the margin to the next line's mode 3 (80 dots,
/// 160 ticks, into it), in M-cycles (8 ticks).
#[test]
fn both_by_line_second_write_lands_before_the_next_line_is_drawn() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = r#"game Margin { target: dmg, edition: 1 }
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster curve scroll.x {
  lines 8..136: WAVE[(line +% t) & 31]
}
raster hills scroll.y {
  lines 8..136: WAVE[(line +% 5) & 31]
}
actor Ball 8x8 sprite ball {}
pool balls: Ball[10]
scene Main {
  raster curve
  raster hills
  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }
  loop {
    t +%= 1
    i = 0
    while i < 3000 max 4000 { i += 1 }
    yield
  }
}
start Main
"#;
    let art = vec![SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }];
    let parses = vec![ldh_syntax::check("margin.ldh", src)];
    let checked = ldh_check::check(&parses);
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_art(&checked, &art).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("raster-rom", "margin");
    let Some(rom) = build(&bin, &work, "margin", &asm) else {
        return;
    };
    let mut serve = Serve::start(&bin, &work, Some(("margin", &rom))).unwrap();
    let body = serve
        .call(Op::Run(RunArgs {
            frames: Some(120),
            raster: true,
            ..RunArgs::default()
        }))
        .unwrap();
    let made = body.raster.expect("a raster timeline");
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let at = |name: &str| {
        sym.lines()
            .find(|l| l.ends_with(&format!(" {name}")))
            .and_then(|l| u16::from_str_radix(&l[3..7], 16).ok())
            .expect(name)
    };
    let (xy, last) = (at("RasterLineXY"), at("RasterLast"));
    let (mut x_worst, mut y_worst, mut ys, mut late) = (0u64, 0u64, 0u32, Vec::new());
    for r in &made.rows {
        for w in &r.writes {
            let Some(t) = w.ticks_into_line else { continue };
            // A handler runs in its line's HBlank; a write in the first
            // half of a line is the line before's, past its end.
            let (t, line) = if t < 456 {
                (t + 912, r.line.map(|l| l.wrapping_sub(1)))
            } else {
                (t, r.line)
            };
            let in_line = line.is_some_and(|l| (49..=62).contains(&l));
            if w.reg == "rSCX" && w.pc < 0x50 && in_line {
                x_worst = x_worst.max(t);
            }
            if w.reg == "rSCY" && (xy..last).contains(&w.pc) {
                ys += 1;
                if in_line {
                    y_worst = y_worst.max(t);
                }
                if w.mode == Some(PpuModeView::Drawing) {
                    late.push(format!("{:?} at {t}", r.line));
                }
            }
        }
    }
    eprintln!(
        "both by line, 10 objects on lines 48-63, main loop busy: {ys} SCY writes; worst SCX at tick {x_worst}, worst SCY at tick {y_worst} (912 a line); margin to the next line's mode 3 (tick 1072): {} M",
        (1072 - y_worst as i64) / 8
    );
    assert!(ys > 1000, "the stretch ran: {ys} SCY writes");
    assert!(late.is_empty(), "SCY written while drawing: {late:?}");
}

/// A band that reads a top-level `let` the lowering cannot fold: power-on
/// computes its cell, as for one a trail reads.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_band_reading_a_computed_let_agrees() {
    let src = program(
        "fn offset(n: u8) -> u8 { return n +% 5 }\nlet OFF: u8 = offset(3)\nraster a scroll.x {\n  lines 8..40: OFF +% t\n  lines 40..80: WAVE[(line +% OFF) & 31]\n}",
        "  raster a",
    );
    agrees("bandlet", &src);
}

/// Scenes that show different bands, one none: a scene's start fills its
/// own bands, whatever the last scene's pages held, and a scene with no
/// band keeps the camera's scroll on every line.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_change_shows_the_new_scenes_bands() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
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
  goto B
}
scene B {
  raster road
  raster hills
  text "B" at (1, 1) on bg
  repeat 6 { t +%= 1; yield }
  goto C
}
scene C {
  text "C" at (1, 1) on bg
  repeat 12 { t +%= 1; yield }
  goto A
}
start A
"#;
    // Away from the scene changes (ticks 7, 14, 27 and 34): a frame
    // after a cut is drawn blank, and ticks run in it.
    agrees_at("bandscenes", src, &[3, 10, 20, 30, 38]);
}

/// Seamless changes between scenes whose bands differ (the second's
/// read the X pages the first's filled), and into and out of a scene
/// with none, each from a tick that overruns its
/// frame: the scene shown moves with the pages a frame takes, so the lag
/// frame shows the last scene's schedule over its pages, and the next
/// frame the new scene's (review rv187 F1). Sampled at and beside each
/// change (gotos in ticks 5, 11 and 17).
#[test]
fn a_seamless_change_shows_the_new_scenes_bands_from_its_first_frame() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster water scroll.x {
  lines 0..72: WAVE[(line +% t) & 31] +% 40
  lines 72..144: 100
}
raster road scroll.x {
  lines 0..144: WAVE[(line +% t +% 9) & 31]
}
raster hills scroll.y {
  lines 16..96: WAVE[line & 31] +% t
}
scene A {
  raster water
  text "A" at (1, 1) on bg
  repeat 5 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B seamless
}
scene B {
  raster road
  raster hills
  text "B" at (1, 1) on bg
  repeat 5 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto C seamless
}
scene C {
  text "C" at (1, 1) on bg
  repeat 5 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto A seamless
}
start A
"#;
    agrees_at("bandseam", src, &[4, 5, 6, 7, 10, 11, 12, 16, 17, 18]);
}

/// A few M-cycles of work that cannot change the bands must not move the
/// sampled frame to another tick (leaf LNiXGK).
#[test]
#[ignore = "pre-release: four ROM builds and raster timelines"]
fn prerelease_a_line_sample_does_not_depend_on_a_few_m_cycles_of_tick_work() {
    for shift in [0, 5, 6, 10] {
        let src = format!(
            "game Bands {{ target: dmg, edition: 1 }}
var t: u8 = 0
var spin: u16 = 0
raster road scroll.x {{
  lines 40..48: t
}}
proc burn(n: u16) {{
  for i in 0..n {{ spin +%= 1 }}
}}
scene S {{
  raster road
  loop {{
    burn({shift})
    t = t + 1
    yield
  }}
}}
start S
"
        );
        let name = format!("line-stop-{shift}");
        let Some(differ) = lines_differ(&name, &src, &[2, 3, 4, 5]) else {
            return;
        };
        assert!(differ.is_empty(), "burn({shift}): {differ:?}");
    }
}

/// With a camera, a line no band names shows the camera's scroll, on
/// either axis, while the bands move theirs; and a tick that overruns
/// its frame (a lag frame) shows the schedule again from the pages it
/// showed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_lines_no_band_names_keep_the_cameras_scroll() {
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
    agrees("bandcam", src);
}
