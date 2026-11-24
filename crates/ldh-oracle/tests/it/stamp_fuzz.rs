//! Review probe (rv277): random stamps on random canvases, ROM against
//! interpreter. LDH_STAMP_SEEDS=<from>..<to> picks the seeds.

use std::collections::BTreeMap;

use gbcli_protocol::{Flip, ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, Placement, TraceShape};
use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::{build, optimized};
use crate::support::{gbcli, workdir};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn flip(r: &mut Rng) -> Flip {
    match r.below(4) {
        0 => Flip::default(),
        1 => Flip::X,
        2 => Flip::Y,
        _ => Flip::Xy,
    }
}

fn sheet(r: &mut Rng, name: &str, frames: u32, cols: u32, rows: u32) -> ConvertedImage {
    let objects = frames * cols * rows;
    let data: Vec<u8> = (0..objects * 32)
        .map(|_| {
            let v = r.next() as u8;
            if r.below(3) == 0 {
                v & (r.next() as u8)
            } else {
                v
            }
        })
        .collect();
    let across = frames * cols;
    let mut tile_map = Vec::new();
    for rr in 0..rows {
        for c in 0..across {
            let (f, col) = (c / cols, c % cols);
            let n = f * cols * rows + rr * cols + col;
            tile_map.push(Some(TileEntry {
                index: n * 2,
                flip: flip(r),
                palette: None,
            }));
        }
    }
    ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: format!("assets/sprites/{name}.png"),
            label: name.to_owned(),
            width: across,
            height: rows,
            tiles: objects * 2,
            frames: Some(frames),
            objects: Some(objects),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map,
            gbc: None,
        },
        data,
    }
}

/// (name, declared w, declared h, frames)
const SPRITES: [(&str, u32, u32, u32); 6] = [
    ("sa", 8, 8, 3),
    ("sb", 8, 16, 2),
    ("sc", 16, 16, 2),
    ("sd", 24, 24, 2),
    ("se", 16, 8, 1),
    ("sf", 32, 32, 1),
];

fn run_seed(seed: u64) -> Result<(), String> {
    let Some(bin) = gbcli() else {
        return Err("no gbcli".into());
    };
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    for _ in 0..4 {
        r.next();
    }
    let mut images = BTreeMap::new();
    let mut decls = String::new();
    let mut order: Vec<usize> = (0..SPRITES.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, r.below(i as u64 + 1) as usize);
    }
    let tags = ["m", "a", "z", "c", "x", "b"];
    let nm = |i: usize| format!("{}{}", tags[i], SPRITES[i].0);
    for &i in &order {
        let (_, w, h, f) = SPRITES[i];
        let n = nm(i);
        let n = n.as_str();
        images.insert(
            n.to_owned(),
            sheet(&mut r, n, f, w.div_ceil(8), h.div_ceil(16)),
        );
        let names: Vec<String> = (0..f).map(|i| format!("{n}{i}")).collect();
        decls += &format!("sprite {n} {w}x{h} ({})\n", names.join(", "));
    }
    let art = Art {
        images,
        ..Art::default()
    };
    let cw = (1 + r.below(31)) * 8;
    let ch = (1 + r.below((192 / (cw / 8)).min(31))) * 8;
    let qw = (1 + r.below(8)) * 8;
    let qh = (1 + r.below(8)) * 8;
    let mut body = String::new();
    body += &format!("  fill(pad, {})\n  fill(q, {})\n", r.below(4), r.below(4));
    for _ in 0..r.below(6) {
        let k = r.below(4);
        match r.below(3) {
            0 => {
                body += &format!(
                    "  hline(pad, {}, {}, {}, {k})\n",
                    r.below(cw),
                    r.below(cw),
                    r.below(ch)
                )
            }
            1 => {
                body += &format!(
                    "  vline(pad, {}, {}, {}, {k})\n",
                    r.below(cw),
                    r.below(ch),
                    r.below(ch)
                )
            }
            _ => body += &format!("  plot(pad, {}, {}, {k})\n", r.below(cw), r.below(ch)),
        }
    }
    body += "  wait 1\n";
    let n = 4 + r.below(8);
    let coord = |r: &mut Rng, side: u64| -> u64 {
        match r.below(6) {
            0 => 240 + r.below(16),
            1 => side.saturating_sub(r.below(10)),
            2 => side + r.below(3),
            3 => r.below(9),
            _ => r.below(side + 8),
        }
    };
    for _ in 0..n {
        let si = r.below(SPRITES.len() as u64) as usize;
        let (_, _, _, frames) = SPRITES[si];
        let name = nm(si);
        let f = r.below(frames as u64);
        let useq = r.below(3) == 0;
        let cv = if useq { "q" } else { "pad" };
        let (sw, sh) = if useq { (qw, qh) } else { (cw, ch) };
        let (x, y) = (coord(&mut r, sw), coord(&mut r, sh));
        if r.below(2) == 0 {
            body += &format!("  vx = {x}\n  vy = {y}\n  stamp({cv}, {name}, {f}, vx, vy)\n");
        } else {
            body += &format!("  stamp({cv}, {name}, {f}, {x}, {y})\n");
        }
        body += "  wait 1\n";
    }
    let ticks = (n + 4) as u32;
    let source = format!(
        "game G {{ target: dmg, edition: 1 }}\ncanvas pad {cw}x{ch}\ncanvas q {qw}x{qh}\n{decls}var vx: u8 = 0\nvar vy: u8 = 0\nscene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n"
    );
    let ctx = format!("seed {seed}: canvas {cw}x{ch}\n{source}");
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("stamp.ldh", &source)]));
    let checked = ldh_check::check(parses);
    if checked.runnable().is_none() {
        return Err(format!("{ctx}\nrefused: {:?}", checked.diagnostics));
    }
    let sheets = ldh_assets::sheets(checked.runnable().unwrap(), &art, &[]);
    let lir = match ldh_lower::lower_with_art(&checked, &sheets) {
        Ok(l) => optimized(l),
        Err(e) => {
            let m = format!("{e:?}");
            if m.contains("WRAM") {
                eprintln!("skip {seed} wram");
                return Ok(());
            }
            return Err(format!("{ctx}\nlower: {m}"));
        }
    };
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).map_err(|e| format!("{ctx}\nemit {e:?}"))?;
    let name = format!("s{seed}");
    let work = workdir("stamp-fuzz", &name);
    let Some(rom) = build(&bin, &work, &name, &asm) else {
        return Err(format!("{ctx}\nbuild failed"));
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut interp = Interp::new(&checked).unwrap();
    interp.set_shape(TraceShape::from_layout(&layout));
    interp.set_placement(Placement {
        sheets: art.images.clone(),
        ..Placement::default()
    });
    let mut records = Vec::new();
    for _ in 0..ticks {
        interp
            .tick(&[])
            .map_err(|e| format!("{ctx}\ninterp {e:?}"))?;
        records.push(interp.record());
    }
    let mut serve = Serve::start(&bin, &work, Some((&format!("fz-{name}"), &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let rom_records =
        run_rom(&mut serve, &plan, &input).map_err(|e| format!("{ctx}\nrom {e:?}"))?;
    let v = compare(&records, &rom_records, &plan.scope(), "rom");
    assert!(v.fields > 0);
    let sums: Vec<u64> = records
        .iter()
        .map(|r| r.canvases.as_ref().unwrap()["pad"].sum as u64)
        .collect();
    if sums.windows(2).filter(|w| w[0] != w[1]).count() == 0 {
        eprintln!("NOCHANGE {seed}");
    }
    if !v.agrees() {
        return Err(format!("{ctx}\n{v}"));
    }
    Ok(())
}

#[test]
#[ignore = "review probe"]
fn prerelease_stamp_fuzz_probe() {
    let spec = std::env::var("LDH_STAMP_SEEDS").unwrap_or_else(|_| "1..5".into());
    let (a, b) = spec.split_once("..").unwrap();
    let (a, b): (u64, u64) = (a.parse().unwrap(), b.parse().unwrap());
    let mut bad = Vec::new();
    for s in a..b {
        if let Err(e) = run_seed(s) {
            eprintln!("FAIL {e}");
            bad.push(s);
        }
    }
    assert!(bad.is_empty(), "failing seeds {bad:?}");
}
