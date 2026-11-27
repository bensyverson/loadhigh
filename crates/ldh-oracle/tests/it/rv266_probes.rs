//! Review rv266's probes of the byte-wise canvas kernel (commit 5f09cb3e):
//! each asserts what the interpreter does and the cartridge must do too, so
//! a red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A small deterministic generator (xorshift64*), so a failing seed is
/// reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Canvas sizes in pixels (each side a multiple of 8, 8 to 248), the
/// tile counts spanning 1, under 8, exactly 8, not a multiple of 8, and
/// the full 256.
const SIZES: [(u16, u16); 12] = [
    (8, 8),     // 1 tile
    (8, 16),    // 2
    (24, 8),    // 3
    (40, 8),    // 5
    (64, 8),    // 8
    (72, 8),    // 9
    (64, 16),   // 16
    (24, 56),   // 21
    (120, 128), // 240
    (248, 8),   // 31
    (8, 248),   // 31, one column
    (136, 16),  // 34
];

/// A coordinate, mostly inside a side of `len` pixels, sometimes at an
/// edge or past it.
fn coord(r: &mut Rng, len: u16) -> u16 {
    match r.below(10) {
        0 => 0,
        1 => len - 1,
        2 => len,
        3 => 255,
        4 => u64::from(len - 1).min(r.below(256)) as u16,
        _ => r.below(u64::from(len)) as u16,
    }
}

/// One random program: `n` canvases of random sizes, drawn on and read
/// for `t` ticks, all named by the one scene so each trickles.
fn random_program(seed: u64, t: usize) -> String {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = 1 + r.below(3) as usize;
    let mut sizes = Vec::new();
    let mut used = 0u32;
    while sizes.len() < n {
        let (w, h) = SIZES[r.below(SIZES.len() as u64) as usize];
        let tiles = u32::from(w / 8) * u32::from(h / 8);
        if used + tiles > 250 {
            break;
        }
        used += tiles;
        sizes.push((w, h));
    }
    if sizes.is_empty() {
        sizes.push((24, 8));
    }
    let mut src = String::from("game G { target: dmg, edition: 1 }\n");
    for (i, (w, h)) in sizes.iter().enumerate() {
        src.push_str(&format!("canvas c{i} {w}x{h}\nvar acc{i}: u8 = 0\n"));
    }
    src.push_str("scene S {\n");
    for _ in 0..t {
        for _ in 0..(1 + r.below(4)) {
            let i = r.below(sizes.len() as u64) as usize;
            let (w, h) = sizes[i];
            let ink = r.below(4);
            match r.below(10) {
                0 | 1 => {
                    let (x, y) = (coord(&mut r, w), coord(&mut r, h));
                    src.push_str(&format!("  plot(c{i}, {x}, {y}, {ink})\n"));
                }
                2..=4 => {
                    let (a, b, y) = (coord(&mut r, w), coord(&mut r, w), coord(&mut r, h));
                    src.push_str(&format!("  hline(c{i}, {a}, {b}, {y}, {ink})\n"));
                }
                5..=6 => {
                    let (x, a, b) = (coord(&mut r, w), coord(&mut r, h), coord(&mut r, h));
                    src.push_str(&format!("  vline(c{i}, {x}, {a}, {b}, {ink})\n"));
                }
                7 => {
                    if r.below(3) == 0 {
                        src.push_str(&format!("  fill(c{i}, {ink})\n"));
                    }
                }
                _ => {
                    let (x, y) = (
                        u64::from(w - 1).min(r.below(u64::from(w))),
                        u64::from(h - 1).min(r.below(u64::from(h))),
                    );
                    let step = if r.below(2) == 0 { 1 } else { -1 };
                    src.push_str(&format!(
                        "  acc{i} = (acc{i} +% extent(c{i}, {x}, {y}, {step})) +% ink_at(c{i}, {x}, {y})\n"
                    ));
                }
            }
        }
        src.push_str("  wait 1\n");
    }
    src.push_str("  loop { yield }\n}\nstart S\n");
    src
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fuzz_random_canvas_programs_agree() {
    let from: u64 = std::env::var("RV266_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let count: u64 = std::env::var("RV266_COUNT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    for seed in from..from + count {
        let t = 24;
        let src = random_program(seed, t);
        agrees_or_is_refused(
            &format!("rv266-fz{seed}"),
            &src,
            &ticks(t as u32 + 4),
            "WRAM",
        );
    }
}

// ---------------------------------------------------------------------
// The trickle's order: the trace compares only a canvas's dirty count, so
// which tiles are left dirty, the cursor and what the slots hold are read
// from the machine at every boundary and held to a model of the
// interpreter's `queue_dirty` (crates/ldh-interp/src/canvas.rs).

use ldh_ir::Input;
use ldh_oracle::gbcli::{
    Plan, Serve, Symbols, read_background_tiles, read_memory, run_rom_observed,
};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// One generated step: per canvas, the tiles (as tile numbers) it plots a
/// changed pixel in.
struct Step {
    plots: Vec<Vec<u16>>,
}

/// A canvas's model: its tiles, its dirty marks and its cursor.
struct Model {
    tiles: u16,
    dirty: Vec<bool>,
    cursor: u16,
}

impl Model {
    fn land(&mut self, mut n: usize) {
        let mut t = self.cursor;
        for _ in 0..self.tiles {
            if n == 0 {
                break;
            }
            if self.dirty[usize::from(t)] {
                self.dirty[usize::from(t)] = false;
                self.cursor = (t + 1) % self.tiles;
                n -= 1;
            }
            t = (t + 1) % self.tiles;
        }
        assert_eq!(n, 0, "more landed than were dirty");
    }

    fn count(&self) -> usize {
        self.dirty.iter().filter(|d| **d).count()
    }
}

/// `shared`: a second scene names every canvas, so each is program state.
fn order_program(seed: u64, steps: usize, shared: bool) -> (String, Vec<(u16, u16)>, Vec<Step>) {
    let mut r = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let n = 1 + r.below(2) as usize;
    let mut sizes = Vec::new();
    let mut used = 0u32;
    if let Ok(v) = std::env::var("RV266_SIZE") {
        let (w, h) = v.split_once('x').unwrap();
        sizes.push((w.parse().unwrap(), h.parse().unwrap()));
        used = 999;
    }
    while sizes.len() < n && used != 999 {
        let (w, h) = SIZES[r.below(SIZES.len() as u64) as usize];
        let tiles = u32::from(w / 8) * u32::from(h / 8);
        if used + tiles > if shared { 150 } else { 240 } {
            break;
        }
        used += tiles;
        sizes.push((w, h));
    }
    if sizes.is_empty() {
        sizes.push((72, 8));
    }
    let mut last: Vec<Vec<u8>> = sizes
        .iter()
        .map(|(w, h)| vec![0; usize::from(w / 8) * usize::from(h / 8)])
        .collect();
    let mut src = String::from("game G { target: dmg, edition: 1 }\n");
    for (i, (w, h)) in sizes.iter().enumerate() {
        src.push_str(&format!("canvas c{i} {w}x{h}\n"));
    }
    src.push_str("scene S {\n");
    let mut out = Vec::new();
    for _ in 0..steps {
        let mut plots = Vec::new();
        for (i, (w, h)) in sizes.iter().enumerate() {
            let rows = u64::from(h / 8);
            let tiles = u64::from(w / 8) * rows;
            let mut picked: Vec<u16> = Vec::new();
            let count = match r.below(4) {
                0 => 0,
                1 => 1 + r.below(3),
                2 => 1 + r.below(12),
                _ => tiles.min(1 + r.below(tiles)),
            };
            for _ in 0..count {
                let t = r.below(tiles) as u16;
                if !picked.contains(&t) {
                    picked.push(t);
                }
            }
            for &t in &picked {
                let (tx, ty) = (u64::from(t) / rows, u64::from(t) % rows);
                let ink = 1 + ((u64::from(last[i][usize::from(t)]) + r.below(3)) % 3) as u8;
                let ink = if ink == last[i][usize::from(t)] {
                    ink % 3 + 1
                } else {
                    ink
                };
                last[i][usize::from(t)] = ink;
                src.push_str(&format!(
                    "  plot(c{i}, {}, {}, {ink})\n",
                    tx * 8 + 6,
                    ty * 8
                ));
            }
            plots.push(picked);
        }
        out.push(Step { plots });
        src.push_str("  wait 1\n");
    }
    src.push_str("  loop { yield }\n}\n");
    if shared {
        src.push_str("scene T {\n");
        for i in 0..sizes.len() {
            src.push_str(&format!("  fill(c{i}, 0)\n"));
        }
        src.push_str("  loop { yield }\n}\n");
    }
    src.push_str("start S\n");
    (src, sizes, out)
}

/// Runs the seed on the ROM, comparing its dirty bits and cursors at every
/// boundary with the model, landing counts taken from the interpreter.
fn check_order(seed: u64, shared: bool) -> Option<String> {
    let bin = gbcli()?;
    let steps = 26;
    let (src, sizes, plan_steps) = order_program(seed, steps, shared);
    let name = format!("rv266-ord{seed}{}", if shared { "s" } else { "o" });
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), &src)];
    let checked = ldh_check::check(&parses);
    let lir = match ldh_lower::lower(&checked) {
        Ok(l) => crate::built_roms::optimized(l),
        Err(e) => {
            eprintln!("{name}: refused: {e}");
            return Some(String::new());
        }
    };
    let asm = ldh_gb::emit(&lir).expect("it emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv266", &name);
    let rom = build(&bin, &work, &name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((&name, &rom))).expect("gbcli serve");
    let input = Input::from_json(&ticks(steps as u32 + 2)).unwrap();
    if std::env::var("RV266_DEBUG").is_ok() {
        std::fs::write(work.join("prog.ldh"), &src).unwrap();
        eprintln!(
            "{name}: sizes {sizes:?}; first steps {:?}",
            plan_steps
                .iter()
                .take(3)
                .map(|s| s.plots.clone())
                .collect::<Vec<_>>()
        );
    }
    let mut seen: Vec<Vec<Vec<u8>>> = Vec::new();
    let records = run_rom_observed(&mut serve, &plan, &input, &mut |_, s| {
        let mut now = Vec::new();
        for c in &lir.canvases {
            let bytes = u32::from(c.tiles().div_ceil(8)) + 2;
            now.push(read_memory(s, c.dirty, bytes)?);
        }
        seen.push(now);
        Ok(())
    })
    .expect("the ROM runs");
    let case = Case {
        name: name.clone(),
        program: name.clone(),
        input: input.clone(),
        layout,
    };
    let want = interpret(&case, &src);
    let mut models: Vec<Model> = sizes
        .iter()
        .map(|(w, h)| {
            let tiles = (w / 8) * (h / 8);
            Model {
                tiles,
                dirty: vec![false; usize::from(tiles)],
                cursor: 0,
            }
        })
        .collect();
    // Boundary 1 is after tick 0: the scene start marks everything and the
    // display-off tick lands it all, from cursor 0.
    let mut report = String::new();
    for t in 0..want.len().min(steps + 2) {
        let counts: Vec<usize> = (0..sizes.len())
            .map(|i| {
                want[t].canvases.as_ref().expect("canvases")[&format!("c{i}")]
                    .dirty
                    .into()
            })
            .collect();
        if std::env::var("RV266_DEBUG").is_ok() {
            eprintln!("{name}: boundary {t}: interpreter dirty {counts:?}");
        }
        for (i, m) in models.iter_mut().enumerate() {
            if t == 0 {
                m.dirty.fill(false);
                m.cursor = 0;
                // the tick-0 draws (step 0) are landed in the same flush
                continue;
            }
            for &tile in plan_steps.get(t).map_or(&[][..], |s| &s.plots[i][..]) {
                m.dirty[usize::from(tile)] = true;
            }
            let n = m.count().checked_sub(counts[i]).unwrap_or_else(|| {
                panic!(
                    "{name}: boundary {t} canvas c{i}: model has {} dirty, interpreter {}; plots {:?}",
                    m.count(),
                    counts[i],
                    plan_steps.get(t).map(|s| s.plots[i].clone())
                )
            });
            m.land(n);
        }
        // The ROM's bytes at boundary t.
        for (i, m) in models.iter().enumerate() {
            let bytes = &seen[t][i];
            let nb = usize::from(m.tiles.div_ceil(8));
            let mut rom_dirty = vec![false; usize::from(m.tiles)];
            for tile in 0..usize::from(m.tiles) {
                rom_dirty[tile] = bytes[tile / 8] & (1 << (tile % 8)) != 0;
            }
            let cursor = u16::from(bytes[nb]) | u16::from(bytes[nb + 1]) << 8;
            if rom_dirty != m.dirty || cursor != m.cursor {
                let at = |v: &[bool]| {
                    v.iter()
                        .enumerate()
                        .filter(|(_, d)| **d)
                        .map(|(t, _)| t.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                report.push_str(&format!(
                    "{name}: boundary {t} canvas c{i} ({} tiles): ROM dirty [{}] cursor {cursor}; model dirty [{}] cursor {}\n",
                    m.tiles,
                    at(&rom_dirty),
                    at(&m.dirty),
                    m.cursor
                ));
            }
        }
        if !report.is_empty() {
            break;
        }
    }
    let _ = records;
    Some(report)
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_trickle_order_and_cursor_match_the_interpreters() {
    let from: u64 = std::env::var("RV266_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let count: u64 = std::env::var("RV266_COUNT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let mut bad = String::new();
    for seed in from..from + count {
        for shared in [false, true] {
            if let Some(r) = check_order(seed, shared) {
                bad.push_str(&r);
            }
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

/// After the draws and enough ticks to land everything, every canvas has
/// no dirty tile and its slots in video memory hold its buffer.
fn landed(name: &str, src: &str, n: u32) -> Option<String> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    let lir = match ldh_lower::lower(&checked) {
        Ok(l) => crate::built_roms::optimized(l),
        Err(e) => {
            eprintln!("{name}: refused: {e}");
            return Some(String::new());
        }
    };
    let asm = ldh_gb::emit(&lir).expect("it emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv266", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let input = Input::from_json(&ticks(n)).unwrap();
    let mut report = String::new();
    let mut last: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = Vec::new();
    run_rom_observed(&mut serve, &plan, &input, &mut |t, s| {
        if t < n {
            return Ok(());
        }
        last.clear();
        for c in &lir.canvases {
            let bytes = u32::from(c.bytes());
            last.push((
                read_memory(s, c.dirty, u32::from(c.tiles().div_ceil(8)) + 2)?,
                read_memory(s, c.buffer, bytes)?,
                read_background_tiles(s, c.first_tile, usize::from(c.tiles()))?,
            ));
        }
        Ok(())
    })
    .expect("the ROM runs");
    for (c, (dirty, buf, slots)) in lir.canvases.iter().zip(&last) {
        let nb = usize::from(c.tiles().div_ceil(8));
        if dirty[..nb].iter().any(|b| *b != 0) {
            report.push_str(&format!(
                "{name}: {} still dirty {:?}\n",
                c.name,
                &dirty[..nb]
            ));
        }
        for t in 0..usize::from(c.tiles()) {
            if dirty[t / 8] & (1 << (t % 8)) == 0
                && buf[t * 16..t * 16 + 16] != slots[t * 16..t * 16 + 16]
            {
                report.push_str(&format!(
                    "{name}: {} tile {t}: slot {:02X?} but buffer {:02X?}\n",
                    c.name,
                    &slots[t * 16..t * 16 + 16],
                    &buf[t * 16..t * 16 + 16]
                ));
            }
        }
    }
    Some(report)
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fuzz_landed_slots_hold_the_buffer() {
    let from: u64 = std::env::var("RV266_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let count: u64 = std::env::var("RV266_COUNT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let mut bad = String::new();
    for seed in from..from + count {
        let t = 14;
        let mut src = random_program(seed ^ 0x5555, t);
        // Idle ticks after the draws, so the trickle drains.
        src = src.replace(
            "  loop { yield }\n}\nstart S\n",
            "  wait 60\n  loop { yield }\n}\nstart S\n",
        );
        if let Some(r) = landed(&format!("rv266-ld{seed}"), &src, t as u32 + 62) {
            bad.push_str(&r);
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

// ---------------------------------------------------------------------
// Several scenes, canvases that are program state and a scene's own, a
// `saved` one with save and restore, cuts, and a goto between.

const MULTI: [(&str, u16, u16, &str); 4] = [
    ("s0", 40, 24, ""),      // program state: both scenes name it
    ("s1", 24, 16, "saved"), // program state, saved
    ("oa", 64, 8, ""),       // A's own
    ("ob", 16, 40, ""),      // B's own
];

fn draw_stmt(r: &mut Rng, names: &[usize], out: &mut String) {
    let i = names[r.below(names.len() as u64) as usize];
    let (c, w, h, _) = MULTI[i];
    let ink = r.below(4);
    match r.below(12) {
        0 | 1 => {
            let (x, y) = (coord(r, w), coord(r, h));
            out.push_str(&format!("  plot({c}, {x}, {y}, {ink})\n"));
        }
        2..=4 => {
            let (a, b, y) = (coord(r, w), coord(r, w), coord(r, h));
            out.push_str(&format!("  hline({c}, {a}, {b}, {y}, {ink})\n"));
        }
        5..=6 => {
            let (x, a, b) = (coord(r, w), coord(r, h), coord(r, h));
            out.push_str(&format!("  vline({c}, {x}, {a}, {b}, {ink})\n"));
        }
        7 => {
            if r.below(3) == 0 {
                out.push_str(&format!("  fill({c}, {ink})\n"));
            }
        }
        8 => out.push_str("  save(0)\n"),
        9 => out.push_str("  restore(0)\n"),
        _ => {
            let x = r.below(u64::from(w));
            let y = r.below(u64::from(h));
            let step = if r.below(2) == 0 { 1 } else { -1 };
            out.push_str(&format!(
                "  acc = (acc +% extent({c}, {x}, {y}, {step})) +% ink_at({c}, {x}, {y})\n"
            ));
        }
    }
}

fn multi_program(seed: u64) -> String {
    let mut r = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let mut src = String::from("game G { target: dmg, edition: 1, sram: 8192 }\n");
    for (c, w, h, saved) in MULTI {
        src.push_str(&format!("canvas {c} {w}x{h} {saved}\n"));
    }
    src.push_str("var acc: u8 = 0\n");
    for (scene, own, other) in [("A", 2usize, "B"), ("B", 3usize, "A")] {
        let names = [0usize, 1, own];
        src.push_str(&format!("scene {scene} {{\n"));
        for _ in 0..(3 + r.below(5)) {
            if r.below(5) == 0 {
                src.push_str("  cut {\n");
                for _ in 0..(1 + r.below(3)) {
                    draw_stmt(&mut r, &names, &mut src);
                }
                src.push_str("  }\n");
            } else {
                for _ in 0..(1 + r.below(3)) {
                    draw_stmt(&mut r, &names, &mut src);
                }
            }
            src.push_str("  wait 1\n");
        }
        // Idle a few ticks so a mid-trickle goto is the case, too.
        if r.below(2) == 0 {
            src.push_str("  wait 2\n");
        }
        src.push_str(&format!("  goto {other}\n}}\n"));
    }
    src.push_str("start A\n");
    src
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fuzz_scenes_cuts_saves_agree() {
    let from: u64 = std::env::var("RV266_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let count: u64 = std::env::var("RV266_COUNT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    for seed in from..from + count {
        let src = multi_program(seed);
        must_agree(&format!("rv266-mz{seed}"), &src, &ticks(60));
    }
}

/// Fields and reads through stored handles, two canvases alternating, so
/// the loaded descriptor's cache changes hands at every call.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_handles_alternate_between_canvases() {
    must_agree(
        "rv266-handles",
        "game G { target: dmg, edition: 1 }
canvas a 40x24
canvas b 16x16
var ha: canvas = a
var hb: canvas = b
var w1: u8 = 0
var h1: u8 = 0
var w2: u8 = 0
var h2: u8 = 0
var p1: bool = false
var p2: bool = false
var i1: u8 = 9
var i2: u8 = 9
var e1: u8 = 9
var e2: u8 = 9
scene S {
  ha = a
  hb = b
  plot(ha, 39, 23, 3)
  plot(hb, 15, 15, 2)
  hline(ha, 0, 39, 23, 1)
  hline(hb, 0, 15, 0, 3)
  w1 = ha.width
  h1 = ha.height
  w2 = hb.width
  h2 = hb.height
  i1 = ink_at(ha, 39, 23)
  i2 = ink_at(hb, 15, 15)
  e1 = extent(ha, 0, 23, 1)
  e2 = extent(hb, 15, 0, -1)
  p1 = ha.pending
  wait 1
  p2 = hb.pending
  p1 = ha.pending
  wait 3
  p1 = ha.pending
  p2 = hb.pending
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// Draws from an actor's handler: DE is the actor's base, which every
/// built-in must hand back, and the actor's fields are read after each.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actors_fields_survive_every_builtin() {
    must_agree(
        "rv266-actor",
        "game G { target: dmg, edition: 1 }
canvas pad 40x24
var seen: u8 = 0
actor K 8x8 {
  n: u8 = 0
  e: u8 = 0
  m: u8 = 0
  every frame {
    hline(pad, 1, 30, n & 15, 1 + (n & 1))
    n += 1
    vline(pad, n & 31, 2, 20, 2)
    n += 1
    e = extent(pad, n & 31, 3, 1)
    n += 1
    plot(pad, n & 31, 4, 3)
    n += 1
    m = ink_at(pad, n & 31, 4) + pad.width + pad.height
    if n == 16 { fill(pad, 2) }
    seen = n +% e +% m
    n += 1
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// A scene's own canvas starts again with cursor 0 (the interpreter's
/// `Pixels::blank`): after a restart whose first tick lands the whole
/// canvas the cursor is where it started, 0. A stale cursor survives the
/// start only if the arm clear misses it.
#[test]
fn a_restarted_scene_resets_its_canvas_cursor() {
    let Some(bin) = gbcli() else { return };
    let name = "rv266-restart";
    let src = "game G { target: dmg, edition: 1 }
canvas pad 160x8
var starts: u8 = 0
scene S {
  starts += 1
  wait 1
  plot(pad, 6, 0, 1)
  plot(pad, 14, 0, 1)
  plot(pad, 22, 0, 1)
  plot(pad, 30, 0, 1)
  plot(pad, 38, 0, 1)
  plot(pad, 46, 0, 1)
  plot(pad, 54, 0, 1)
  plot(pad, 62, 0, 1)
  plot(pad, 70, 0, 1)
  plot(pad, 78, 0, 1)
  plot(pad, 86, 0, 1)
  plot(pad, 94, 0, 1)
  wait 3
  if starts < 2 { goto S }
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("it lowers"));
    let asm = ldh_gb::emit(&lir).expect("it emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv266", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let input = Input::from_json(&ticks(12)).unwrap();
    let c = &lir.canvases[0];
    let mut cursors = Vec::new();
    run_rom_observed(&mut serve, &plan, &input, &mut |_, s| {
        let b = read_memory(s, c.dirty + 3, 2)?;
        cursors.push(u16::from(b[0]) | u16::from(b[1]) << 8);
        Ok(())
    })
    .expect("the ROM runs");
    // Boundary 6 or so is after the restart's first tick; the run before
    // it left the cursor past tile 7.
    assert!(
        cursors.contains(&7),
        "the first run lands 7 tiles: {cursors:?}"
    );
    let restart = cursors.iter().position(|c| *c == 7).unwrap();
    let after: Vec<_> = cursors[restart + 1..].to_vec();
    // After the restart's first tick (whole canvas, display off) the
    // cursor is 0 again, then moves with the second run's own landing.
    assert!(
        after.contains(&0),
        "the cursor returns to 0 after the restart: {cursors:?}"
    );
}

/// Handle 255 (the 256th canvas): CvLoad compares handle + 1 with
/// `wCvLoaded`, 0 meaning none loaded, and 255 + 1 wraps to 0. Not
/// reachable today: the lowering refuses the 256th canvas for want of a
/// tile (this probe passes by that refusal, and would go red on the wrap
/// if the refusal were lifted).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_256th_canvas_loads_its_descriptor() {
    let mut src = String::from("game G { target: dmg, edition: 1 }\n");
    for i in 0..256 {
        src.push_str(&format!("canvas c{i:03} 8x8\n"));
    }
    src.push_str(
        "var got: u8 = 9
scene S {
  plot(c255, 3, 3, 3)
  got = ink_at(c255, 3, 3)
  wait 2
  loop { yield }
}
start S
",
    );
    agrees_or_is_refused("rv266-h255", &src, &ticks(5), "");
}
