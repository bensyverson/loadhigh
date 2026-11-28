//! Every whole frame a ROM draws from power-on, against the pictures the
//! interpreter shows after each tick (review rv187; leaf Z0fLkr). A
//! picture is each line's (SCX, SCY), whether the window shows on it and
//! whether objects do: the scroll from gbcli's raster timeline (`drawn`),
//! the window and object bits replayed from its register writes (WX, WY,
//! LCDC), each landing on the first line drawn after it; a line a `show`
//! band blanks is one whose LCDC bit 0 is clear (it hides the window too,
//! and bit 1 hides the objects). A frame must be
//! some tick's whole picture, scroll and window together (a lag frame
//! repeats the last), and no scroll or window register may change while a
//! line is drawn. The first frame after the LCD turns on is skipped: the
//! hardware draws it blank.

use gbcli_protocol::{Op, PpuModeView, RunArgs};
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

/// gbcli's ticks into a line (912 a line) when its drawing starts, after
/// the 80-dot object scan.
const DRAWING_STARTS: u64 = 160;

/// One frame: per line, SCX, SCY, the window shown, objects shown.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Picture {
    scx: Vec<u8>,
    scy: Vec<u8>,
    window: Vec<bool>,
    objects: Vec<bool>,
    /// False on a line a `show` band blanks.
    shown: Vec<bool>,
}

/// The window and object bits per line of a scene showing `rows` (bit r
/// for screen row r) under a top HUD of `hud` rows; objects count as shown
/// everywhere in a program that draws none.
fn window_lines(rows: u32, hud: u8, sprites: bool) -> (Vec<bool>, Vec<bool>) {
    let window = (0..144).map(|l| rows & (1 << (l / 8)) != 0).collect();
    let objects = (0..144)
        .map(|l| !sprites || hud == 0 || l >= 8 * usize::from(hud))
        .collect();
    (window, objects)
}

/// The interpreter's picture after each of `0..n` ticks, index 0 the
/// screen before the first tick's frame (every line at scroll 0, the
/// boot's LCDC).
fn interp_pictures(
    checked: &ldh_check::Checked<'_>,
    lir: &ldh_ir::lir::Program,
    sprites: bool,
    n: u32,
) -> Vec<Picture> {
    let mut interp = ldh_interp::Interp::new(checked).unwrap();
    let window_of = |name: &str| {
        let s = lir.scenes.iter().find(|s| s.name == name).expect("a scene");
        window_lines(s.window_rows, s.hud_rows, sprites)
    };
    // Before the first tick, the boot's LCDC: no window, no objects.
    let mut out = vec![Picture {
        scx: vec![0; 144],
        scy: vec![0; 144],
        window: vec![false; 144],
        objects: vec![!sprites; 144],
        shown: vec![true; 144],
    }];
    for _ in 0..n {
        interp.tick(&[]).unwrap();
        let bands = interp.bands();
        let camera = interp.record().camera;
        let (cx, cy) = ((camera.x >> 8) as u8, (camera.y >> 8) as u8);
        let (window, objects) = window_of(interp.scene());
        let shown: Vec<bool> = (0..144).map(|l| bands.show[l] != Some(false)).collect();
        // A blank line shows neither the window nor objects.
        let blank = |v: Vec<bool>, keep: bool| {
            v.iter()
                .zip(&shown)
                .map(|(&x, &s)| if s { x } else { keep })
                .collect()
        };
        out.push(Picture {
            scx: (0..144).map(|l| bands.scroll_x[l].unwrap_or(cx)).collect(),
            scy: (0..144).map(|l| bands.scroll_y[l].unwrap_or(cy)).collect(),
            window: blank(window, false),
            objects: blank(objects, !sprites),
            shown,
        });
    }
    out
}

/// The registers the window's bits are read from, as a line is drawn.
#[derive(Clone, Copy)]
struct Regs {
    lcdc: u8,
    wy: u8,
    wx: u8,
}

/// What is wrong with the frames `source`'s ROM draws over `frames`
/// frames from power-on, `art` its sheets; None without gbcli.
pub(crate) fn every_frame_with(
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
    let sprites = asm.contains("DEF SPRITES EQU 1");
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
    // Scroll and window registers by index, as last written.
    let watched = ["rSCX", "rSCY", "rWX", "rWY", "rLCDC"];
    let mut now: [Option<u8>; 5] = [None; 5];
    let mut off_frames = std::collections::HashSet::new();
    // Each window write: the frame and line it is first drawn on, in order.
    let mut writes: Vec<(u32, u16, usize, u8)> = Vec::new();
    for r in &made.rows {
        if r.line.is_none() {
            off_frames.insert(r.frame);
        }
        for w in &r.writes {
            let Some(i) = watched.iter().position(|&x| x == w.reg) else {
                continue;
            };
            if w.mode == Some(PpuModeView::Drawing) && now[i].is_some_and(|v| v != w.value) {
                bad.push(format!(
                    "frame {}: {} = {} written by ${:04X} while line {:?} was drawn",
                    r.frame, w.reg, w.value, w.pc, r.line
                ));
            }
            now[i] = Some(w.value);
            if i >= 2 {
                // A write before the line's drawing starts (its object
                // scan, or the few dots at a line's start that STAT reads
                // as mode 0) is drawn on it; any later one on the next.
                let early = w.ticks_into_line.is_some_and(|t| t < DRAWING_STARTS)
                    || w.mode == Some(PpuModeView::OamScan);
                let line = match r.line {
                    None => 0,
                    Some(l) if early => u16::from(l),
                    Some(l) => u16::from(l) + 1,
                };
                writes.push((r.frame, line, i, w.value));
            }
        }
    }
    writes.sort_by_key(|&(f, l, _, _)| (f, l));
    let pics = interp_pictures(&checked, &lir, sprites, frames + 20);
    let mut regs = Regs {
        lcdc: 0x91,
        wy: 0,
        wx: 0,
    };
    let mut next = 0;
    let mut first = true;
    let mut compared = 0u32;
    for f in &made.drawn {
        if f.first_line != 0 || f.scx.len() != 144 {
            continue;
        }
        let mut window = Vec::with_capacity(144);
        let mut objects = Vec::with_capacity(144);
        let mut shown = Vec::with_capacity(144);
        for line in 0..144u16 {
            while let Some(&(wf, wl, i, v)) = writes.get(next) {
                if (wf, wl) > (f.frame, line) {
                    break;
                }
                match i {
                    2 => regs.wx = v,
                    3 => regs.wy = v,
                    _ => regs.lcdc = v,
                }
                next += 1;
            }
            let bg = regs.lcdc & 0x01 != 0;
            shown.push(bg);
            window
                .push(bg && regs.lcdc & 0x20 != 0 && u16::from(regs.wy) <= line && regs.wx <= 166);
            objects.push(!sprites || regs.lcdc & 0x02 != 0);
        }
        if first || off_frames.contains(&(f.frame.wrapping_sub(1))) {
            first = false;
            continue;
        }
        compared += 1;
        let got = Picture {
            scx: f.scx.clone(),
            scy: f.scy.clone(),
            window,
            objects,
            shown,
        };
        if !pics.contains(&got) {
            bad.push(nearest(f.frame, &got, &pics));
        }
    }
    if compared * 2 < frames {
        bad.push(format!("only {compared} whole frames compared of {frames}"));
    }
    eprintln!("{name}: {compared} frames compared");
    Some(bad)
}

/// The report for a frame that is no tick's picture: the nearest, by
/// lines that differ.
fn nearest(frame: u32, got: &Picture, pics: &[Picture]) -> String {
    let differs = |p: &Picture, l: usize| {
        p.scx[l] != got.scx[l]
            || p.scy[l] != got.scy[l]
            || p.window[l] != got.window[l]
            || p.objects[l] != got.objects[l]
            || p.shown[l] != got.shown[l]
    };
    let (k, d) = pics
        .iter()
        .enumerate()
        .map(|(k, p)| (k, (0..144).filter(|&l| differs(p, l)).collect::<Vec<_>>()))
        .min_by_key(|(_, d)| d.len())
        .unwrap();
    let p = &pics[k];
    let show: Vec<String> = d
        .iter()
        .take(8)
        .map(|&l| {
            format!(
                "line {l}: ROM ({}, {}, window {}, objects {}, shown {}) interp ({}, {}, window {}, objects {}, shown {})",
                got.scx[l],
                got.scy[l],
                got.window[l],
                got.objects[l],
                got.shown[l],
                p.scx[l],
                p.scy[l],
                p.window[l],
                p.objects[l],
                p.shown[l]
            )
        })
        .collect();
    format!(
        "frame {frame}: no tick's picture; nearest is after tick {k} ({} lines differ: {})",
        d.len(),
        show.join("; ")
    )
}

/// The continuous run has no tick stop to mistake for a take. A few
/// M-cycles of picture-invariant work still leaves every frame a tick's
/// picture (leaf LNiXGK).
#[test]
#[ignore = "pre-release: two ROM builds and 60-frame raster timelines"]
fn prerelease_every_frame_agrees_at_two_tick_costs() {
    for shift in [5, 6] {
        let source = format!(
            "game Frames {{ target: dmg, edition: 1 }}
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
        let name = format!("frames-stop-{shift}");
        let Some(bad) = every_frame_with(&name, &source, 60, &[]) else {
            return;
        };
        assert!(bad.is_empty(), "burn({shift}): {bad:?}");
    }
}
