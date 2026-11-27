//! The canvas built-ins' edge cases on the cartridge agree with the
//! interpreter (04 §7 ▸ Canvases; leaf 3THajO, which rewrote canvas.asm's
//! hot paths byte by byte): runs that start and end mid-byte and on byte
//! boundaries, of length 0, 1 and 2, clipped at each edge, on canvases 8
//! and 248 pixels wide, `fill` over partly changed tiles, `extent` both
//! ways at both edges, and the trickle beside other queue traffic.
//!
//! The drawing cases are drawn through a stored handle in a scene that
//! does not name the canvas (`B<k>`), so no trickle lands its tiles there
//! and each record's `dirty` is every tile marked so far (04 §7 ▸
//! Canvases: only the canvases a scene names trickle). The tick after a
//! case changes one pixel in each tile of the case's run, so a tile marked
//! in place of another shows as one more dirty tile on one side. Scene `A`
//! names every canvas, so its start marks them all and its first tick,
//! with the display off, lands them: each case starts with none dirty.

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, read_background_tiles, read_memory, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// A canvas the drawing cases use: its name and size in pixels.
struct Pad {
    name: &'static str,
    width: u16,
    height: u16,
}

const PAD: Pad = Pad {
    name: "pad",
    width: 40,
    height: 24,
};
const WIDE: Pad = Pad {
    name: "wide",
    width: 248,
    height: 16,
};
const THIN: Pad = Pad {
    name: "thin",
    width: 8,
    height: 16,
};
const PADS: [&Pad; 3] = [&PAD, &WIDE, &THIN];

/// One drawing case: its statements (through the handle `h_<canvas>`) and
/// the tiles, as (tx, ty), whose pixels the probe tick changes.
struct Draw {
    body: String,
    tiles: Vec<(u16, u16)>,
}

fn handle(p: &Pad) -> String {
    format!("h_{}", p.name)
}

/// `hline(p, x0, x1, y, ink)` and the tiles of its clipped run.
fn hline(p: &Pad, x0: u16, x1: u16, y: u16, ink: u8) -> Draw {
    let last = x1.min(p.width - 1);
    let tiles = if y < p.height && x0 <= last {
        (x0 / 8..=last / 8).map(|tx| (tx, y / 8)).collect()
    } else {
        Vec::new()
    };
    Draw {
        body: format!("  hline({}, {x0}, {x1}, {y}, {ink})\n", handle(p)),
        tiles,
    }
}

/// `vline(p, x, y0, y1, ink)` and the tiles of its clipped run.
fn vline(p: &Pad, x: u16, y0: u16, y1: u16, ink: u8) -> Draw {
    let last = y1.min(p.height - 1);
    let tiles = if x < p.width && y0 <= last {
        (y0 / 8..=last / 8).map(|ty| (x / 8, ty)).collect()
    } else {
        Vec::new()
    };
    Draw {
        body: format!("  vline({}, {x}, {y0}, {y1}, {ink})\n", handle(p)),
        tiles,
    }
}

/// `plot(p, x, y, ink)` and its tile.
fn plot(p: &Pad, x: u16, y: u16, ink: u8) -> Draw {
    let tiles = if x < p.width && y < p.height {
        vec![(x / 8, y / 8)]
    } else {
        Vec::new()
    };
    Draw {
        body: format!("  plot({}, {x}, {y}, {ink})\n", handle(p)),
        tiles,
    }
}

/// Several draws as one case, their tiles together.
fn all(draws: Vec<Draw>) -> Draw {
    let mut body = String::new();
    let mut tiles = Vec::new();
    for d in draws {
        body.push_str(&d.body);
        for t in d.tiles {
            if !tiles.contains(&t) {
                tiles.push(t);
            }
        }
    }
    Draw { body, tiles }
}

/// The probe of one tile: a pixel in its top row that changes whatever
/// its ink, so the tile is marked dirty on both sides.
fn probe(p: &Pad, (tx, ty): (u16, u16)) -> String {
    let (x, y) = (tx * 8 + 6, ty * 8);
    let h = handle(p);
    format!(
        "  if ink_at({h}, {x}, {y}) == 1 {{ plot({h}, {x}, {y}, 2) }} else {{ plot({h}, {x}, {y}, 1) }}\n"
    )
}

/// The program running `cases` in turn, each on its canvas, and the
/// ticks it needs.
fn program(cases: &[(&Pad, Draw)]) -> (String, u32) {
    let mut src = String::from("game G { target: dmg, edition: 1 }\n");
    for p in PADS {
        src.push_str(&format!("canvas {} {}x{}\n", p.name, p.width, p.height));
    }
    for p in PADS {
        src.push_str(&format!("var {}: canvas = {}\n", handle(p), p.name));
    }
    src.push_str("var step: u8 = 0\nscene A {\n");
    for p in PADS {
        src.push_str(&format!("  {} = {}\n", handle(p), p.name));
    }
    src.push_str("  wait 2\n");
    for k in 0..cases.len() {
        src.push_str(&format!("  if step == {k} {{ goto B{k} }}\n"));
    }
    src.push_str("  loop { yield }\n}\n");
    for (k, (p, d)) in cases.iter().enumerate() {
        src.push_str(&format!("scene B{k} {{\n{}  wait 1\n", d.body));
        for &t in &d.tiles {
            src.push_str(&probe(p, t));
        }
        src.push_str("  wait 1\n  step += 1\n  goto A\n}\n");
    }
    src.push_str("start A\n");
    // A: its start, two waits and the goto; B: its start, two waits.
    (src, 8 * cases.len() as u32 + 6)
}

fn must_agree_cases(name: &str, cases: Vec<(&Pad, Draw)>) {
    let (src, n) = program(&cases);
    must_agree(name, &src, &ticks(n));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_hline_runs_agree_at_every_edge() {
    let p = &PAD;
    must_agree_cases(
        "canvas-edges-hline",
        vec![
            (p, hline(p, 0, 39, 0, 3)),   // the whole top row
            (p, hline(p, 0, 39, 0, 3)),   // again: nothing changes
            (p, hline(p, 0, 39, 0, 1)),   // the same pixels, one plane
            (p, hline(p, 0, 0, 23, 1)),   // one pixel, bottom left
            (p, hline(p, 39, 39, 5, 2)),  // one pixel at the right edge
            (p, hline(p, 3, 4, 9, 1)),    // two, inside a byte
            (p, hline(p, 7, 8, 9, 2)),    // two, across a byte boundary
            (p, hline(p, 8, 15, 10, 3)),  // one whole byte
            (p, hline(p, 8, 16, 11, 1)),  // a whole byte and one bit
            (p, hline(p, 7, 15, 12, 2)),  // one bit and a whole byte
            (p, hline(p, 9, 30, 12, 3)),  // mid-byte to mid-byte
            (p, hline(p, 9, 30, 12, 3)),  // again: nothing changes
            (p, hline(p, 5, 4, 3, 3)),    // start past end
            (p, hline(p, 35, 255, 8, 3)), // clipped right
            (p, hline(p, 40, 60, 8, 3)),  // past the right edge
            (p, hline(p, 0, 39, 24, 3)),  // past the bottom
            (p, hline(p, 0, 255, 255, 1)),
            (p, hline(p, 16, 23, 16, 0)), // ink 0 where it is 0
            (p, all(vec![hline(p, 0, 39, 17, 2), hline(p, 4, 35, 17, 1)])),
            (p, all(vec![plot(p, 20, 20, 3), hline(p, 18, 22, 20, 3)])),
        ],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_hline_runs_agree_on_the_widest_and_narrowest_canvases() {
    let (w, t) = (&WIDE, &THIN);
    must_agree_cases(
        "canvas-edges-hline-wide",
        vec![
            (w, hline(w, 0, 255, 3, 2)),
            (w, hline(w, 0, 247, 3, 3)),
            (w, hline(w, 240, 247, 15, 1)),
            (w, hline(w, 247, 247, 0, 3)),
            (w, hline(w, 1, 246, 8, 1)),
            (w, hline(w, 248, 255, 8, 1)),
            (t, hline(t, 0, 7, 0, 3)),
            (t, hline(t, 0, 255, 15, 2)),
            (t, hline(t, 3, 5, 8, 1)),
            (t, hline(t, 8, 9, 0, 3)),
            (t, hline(t, 7, 7, 7, 1)),
        ],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_vline_runs_agree_across_tile_rows_and_edges() {
    let (p, w, t) = (&PAD, &WIDE, &THIN);
    must_agree_cases(
        "canvas-edges-vline",
        vec![
            (p, vline(p, 0, 0, 23, 3)),    // the whole left column
            (p, vline(p, 0, 0, 23, 3)),    // again: nothing changes
            (p, vline(p, 0, 0, 23, 2)),    // one plane changes
            (p, vline(p, 39, 0, 255, 2)),  // the right edge, clipped below
            (p, vline(p, 5, 7, 8, 1)),     // two, across a tile row
            (p, vline(p, 5, 8, 15, 2)),    // one whole tile
            (p, vline(p, 6, 6, 6, 3)),     // one pixel
            (p, vline(p, 9, 3, 20, 1)),    // mid-tile to mid-tile
            (p, vline(p, 10, 5, 4, 1)),    // start past end
            (p, vline(p, 40, 0, 23, 3)),   // past the right edge
            (p, vline(p, 12, 24, 30, 3)),  // past the bottom
            (p, vline(p, 12, 20, 255, 1)), // clipped below
            (p, vline(p, 13, 0, 23, 0)),   // ink 0 where it is 0
            (p, all(vec![plot(p, 14, 12, 3), vline(p, 14, 10, 13, 3)])),
            (w, vline(w, 247, 0, 15, 3)),
            (w, vline(w, 0, 0, 255, 1)),
            (w, vline(w, 128, 15, 15, 2)),
            (t, vline(t, 7, 0, 15, 2)),
            (t, vline(t, 0, 3, 12, 1)),
            (t, vline(t, 8, 0, 15, 3)),
        ],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fill_and_plot_mark_only_the_tiles_they_change() {
    let (p, t) = (&PAD, &THIN);
    let fill = |p: &Pad, ink: u8| Draw {
        body: format!("  fill({}, {ink})\n", handle(p)),
        tiles: Vec::new(),
    };
    must_agree_cases(
        "canvas-edges-fill",
        vec![
            (p, fill(p, 0)), // ink 0 on ink 0: nothing
            (p, fill(p, 2)),
            (p, fill(p, 2)), // again: nothing
            (p, all(vec![plot(p, 0, 0, 1), plot(p, 39, 23, 3)])),
            (p, fill(p, 2)), // two tiles change back
            (p, all(vec![plot(p, 17, 9, 2), plot(p, 17, 9, 2)])), // unchanged
            (p, plot(p, 40, 0, 3)),
            (p, plot(p, 0, 24, 3)),
            (p, all(vec![hline(p, 8, 15, 15, 1), fill(p, 1)])),
            (p, all(vec![fill(p, 3), plot(p, 20, 20, 0)])),
            (p, fill(p, 0)),
            (t, fill(t, 1)),
            (t, all(vec![plot(t, 7, 15, 2), fill(t, 1)])),
        ],
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_extent_agrees_both_ways_at_both_edges() {
    // Rows of runs drawn in tick 0, then each read in its own `var`.
    let reads: [(&str, u16, u16, i8); 26] = [
        ("pad", 0, 0, 1),   // a uniform row: to the right edge
        ("pad", 39, 0, -1), // and to the left edge
        ("pad", 39, 0, 1),  // at the right edge already
        ("pad", 0, 0, -1),  // at the left edge already
        ("pad", 10, 1, 1),  // a run ending on a byte's last bit
        ("pad", 10, 1, -1), // and starting on a byte's first
        ("pad", 8, 1, 1),
        ("pad", 15, 1, -1),
        ("pad", 3, 2, 1), // runs inside one byte
        ("pad", 5, 2, -1),
        ("pad", 2, 2, 1), // a one-pixel run
        ("pad", 2, 2, -1),
        ("pad", 20, 3, 1), // ink 2 between ink 1, across bytes
        ("pad", 20, 3, -1),
        ("pad", 30, 4, 1), // ink 3 to the right edge
        ("pad", 30, 4, -1),
        ("wide", 100, 5, 1), // a whole row of the widest canvas
        ("wide", 100, 5, -1),
        ("wide", 247, 6, -1), // a run of ink 1 from the right edge
        ("wide", 0, 6, 1),
        ("thin", 4, 7, 1),
        ("thin", 4, 7, -1),
        ("pad", 2, 5, 1),   // ink 1 up to ink 3 two bytes on: the high
        ("pad", 37, 5, -1), // plane alone differs, each way
        ("pad", 2, 6, 1),   // ink 3 up to ink 1: the same, the run's
        ("pad", 37, 6, -1), // high plane set
    ];
    let mut src = String::from(
        "game G { target: dmg, edition: 1 }
canvas pad 40x24
canvas wide 248x16
canvas thin 8x16
",
    );
    for k in 0..reads.len() {
        src.push_str(&format!("var e{k}: u8 = 0\n"));
    }
    // One draw and one read a tick: before leaf 3THajO a tick of several
    // took more than the oracle's then 10 frames a tick boundary (120 since leaf ld7Mtd).
    let draws = [
        "hline(pad, 8, 15, 1, 3)",
        "hline(pad, 3, 5, 2, 1)",
        "hline(pad, 0, 39, 3, 1)",
        "hline(pad, 17, 26, 3, 2)",
        "hline(pad, 24, 39, 4, 3)",
        "hline(wide, 0, 247, 5, 2)",
        "hline(wide, 9, 247, 6, 1)",
        "hline(wide, 3, 3, 6, 1)",
        "hline(thin, 1, 6, 7, 3)",
        "hline(pad, 0, 39, 5, 1)",
        "hline(pad, 20, 21, 5, 3)",
        "hline(pad, 0, 39, 6, 3)",
        "hline(pad, 20, 21, 6, 1)",
    ];
    src.push_str("scene S {\n");
    for d in draws {
        src.push_str(&format!("  {d}\n  wait 1\n"));
    }
    for (k, (c, x, y, step)) in reads.iter().enumerate() {
        src.push_str(&format!(
            "  e{k} = extent({c}, {x}, {y}, {step})\n  wait 1\n"
        ));
    }
    src.push_str("  loop { yield }\n}\nstart S\n");
    let n = (draws.len() + reads.len()) as u32 + 3;
    must_agree("canvas-edges-extent", &src, &ticks(n));
}

/// A scene's own canvas is ink 0 in every byte at each start, its pixel
/// rows 7 included: the start zeroes the scene's arm of the union, where
/// the canvas is (ldh-gb lifecycle.rs; canvases.rs ▸ scene_start).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scenes_own_canvas_is_cleared_in_every_byte() {
    must_agree(
        "canvas-edges-clear",
        "game G { target: dmg, edition: 1 }
canvas pad 24x16
var starts: u8 = 0
scene S {
  starts += 1
  wait 1
  fill(pad, 3)
  wait 1
  if starts < 3 { goto S }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// What the trickle lands is the buffer: after drawing, a cut's landing
/// and the queued trickle have drained, each canvas's tile slots in video
/// memory hold its buffer's bytes (the trace compares only the buffer and
/// the dirty count, so this reads the slots).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_landed_tiles_are_the_buffer() {
    let src = "game G { target: dmg, edition: 1 }
canvas pad 32x24
canvas other 16x8
scene S {
  hline(pad, 1, 30, 3, 2)
  vline(pad, 5, 0, 23, 3)
  plot(other, 15, 7, 1)
  wait 1
  fill(pad, 1)
  hline(pad, 0, 31, 23, 2)
  wait 1
  cut {
    vline(pad, 31, 0, 23, 3)
    hline(other, 0, 15, 7, 2)
  }
  wait 1
  plot(pad, 31, 23, 0)
  plot(other, 0, 0, 3)
  loop { yield }
}
start S
";
    must_agree("canvas-edges-landed", src, &ticks(20));
    let Some(bin) = gbcli() else {
        eprintln!("skipped canvas-edges-landed's slots: no gbcli");
        return;
    };
    let name = "canvas-edges-slots";
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("it lowers"));
    let asm = ldh_gb::emit(&lir).expect("it emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("canvas-edges", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let input = Input::from_json(&ticks(20)).unwrap();
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let last = records.last().expect("a record");
    for c in &lir.canvases {
        assert_eq!(
            last.canvases.as_ref().map(|m| m[&c.name].dirty),
            Some(0),
            "{}: every tile landed",
            c.name
        );
        let bytes = u32::from(c.bytes());
        let buffer = read_memory(&mut serve, c.buffer, bytes).expect("the buffer");
        let slots = read_background_tiles(&mut serve, c.first_tile, usize::from(c.tiles()))
            .expect("the slots");
        assert!(buffer.iter().any(|b| *b != 0), "{}: drawn", c.name);
        assert_eq!(slots, buffer, "{}: its slots hold its buffer", c.name);
    }
}

/// Rows at and past 128 lie a page on in their column (CvRowAddr's 2y
/// carries): every built-in on a canvas 200 pixels tall.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rows_past_127_agree() {
    must_agree(
        "canvas-edges-tall",
        "game G { target: dmg, edition: 1 }
canvas tall 16x200
var a: u8 = 9
var b: u8 = 9
var c: u8 = 9
var d: u8 = 9
scene S {
  plot(tall, 3, 128, 1)
  plot(tall, 12, 199, 3)
  hline(tall, 2, 13, 127, 2)
  hline(tall, 0, 15, 128, 3)
  hline(tall, 5, 200, 199, 1)
  wait 1
  vline(tall, 9, 120, 136, 2)
  vline(tall, 15, 0, 255, 1)
  a = ink_at(tall, 3, 128)
  b = extent(tall, 0, 128, 1)
  c = extent(tall, 15, 199, -1)
  d = ink_at(tall, 9, 130)
  wait 1
  fill(tall, 2)
  wait 1
  plot(tall, 0, 199, 1)
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// A first tick that fills, rules and scans a 248-pixel canvas and lands
/// it whole, with the display off: about 20 frames before leaf 3THajO,
/// past the oracle's then 10-frame boundary (120 since leaf ld7Mtd) (`budget_exhausted … never
/// held`); about 2 since.
#[test]
fn a_heavy_first_tick_fits_the_oracles_boundary() {
    must_agree(
        "canvas-edges-heavy",
        "game G { target: dmg, edition: 1 }
canvas pad 248x24
var a: u8 = 9
var b: u8 = 9
scene S {
  fill(pad, 3)
  hline(pad, 0, 255, 0, 1)
  hline(pad, 0, 255, 23, 2)
  a = extent(pad, 0, 0, 1)
  b = extent(pad, 247, 23, -1)
  vline(pad, 100, 0, 23, 1)
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// The trickle over many ticks beside a text that changes every tick and
/// drawing that dirties more tiles than one tick lands.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_trickle_agrees_beside_other_queue_traffic() {
    must_agree(
        "canvas-edges-traffic",
        "game G { target: dmg, edition: 1 }
canvas pad 64x40
var t: u8 = 0
var p: bool = false
scene S {
  blit(pad, 0, 0)
  every frame {
    t +%= 7
    text \"{t} {t}\" at (0, 12)
    p = pad.pending
  }
  wait 1
  var y: u8 = 0
  loop {
    hline(pad, 3, 60, y, (y & 3))
    vline(pad, y, 0, 39, ((y + 1) & 3))
    y +%= 5
    if y > 39 { y -= 39 }
    wait 1
  }
}
start S
",
        &ticks(40),
    );
}
