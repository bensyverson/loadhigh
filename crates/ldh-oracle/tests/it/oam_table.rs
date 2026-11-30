//! The ROM's object table (04 §7 ▸ Sprites; ldh-gb sprites.asm): what an
//! entry costs, and the shadow OAM against the interpreter's table, byte
//! for byte at every tick: each entry's
//! Y and X as OAM holds them (0 for a coordinate outside a byte), its
//! flips, and the tile data its tile number names in video memory; every
//! entry past the table hidden. Actors cross all four edges at fractional
//! speeds, so a coordinate's high byte comes and goes; frames wider and
//! taller than a coordinate's last screenful reach past 255; one frame
//! has clear units, one is all clear and one is declared but not drawn; some
//! actors are flipped or hidden;
//! the table fills and the actors past it are dropped.
//! The screen comparisons (rv121_probes.rs, sprite_parts_rom.rs) see
//! none of a hidden object's bytes.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, Op, RunArgs, RunMeasure, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, Placement};
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::gbcli::{Plan, Serve, Steps, Symbols};

use crate::built_roms::{build, optimized};
use crate::sprite_parts_rom::{hat, lead};
use crate::support::{gbcli, workdir};

const OAM_BYTES: u16 = 160;
const VRAM: u16 = 0x8000;
/// The objects' tile block.
const VRAM_BYTES: u16 = 0x800;
const TICKS: u32 = 130;

/// A `gbcli-pixels` sheet of `frames` frames across, each `width` by
/// `height`, a unit (8x16) clear where `clear` says so. Each unit's
/// pattern differs by its column, row and frame, and every second column
/// mirrors the one before it, so gbcli stores flipped entries too.
fn sheet(width: u32, height: u32, frames: u32, clear: impl Fn(u32, u32, u32) -> bool) -> String {
    let mut rows = String::new();
    for y in 0..height {
        for frame in 0..frames {
            for x in 0..width {
                let (col, row) = (x / 8, y / 16);
                let (dx, dy) = (x % 8, y % 16);
                let (pair, dx) = match col % 2 {
                    1 => (col - 1, 7 - dx),
                    _ => (col, dx),
                };
                let seed = pair + 3 * row + 5 * frame;
                rows.push(if clear(frame, col, row) {
                    '.'
                } else if dx == 0 || dy == seed % 16 {
                    '3'
                } else if dx <= seed % 6 {
                    '1'
                } else if dy % 5 == seed % 5 {
                    '2'
                } else {
                    '.'
                });
            }
        }
        rows.push('\n');
    }
    format!(
        "format gbcli-pixels 1\nsize {} {height}\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}",
        width * frames
    )
}

const ASSETS: &str = r#"sprite big 32x32 from "big.pixels" (full, holes, ghost, undrawn)
sprite dot 8x16 from "dot.pixels" (d)
sprite wide 80x16 from "wide.pixels" (w)
sprite tall 8x128 from "tall.pixels" (t)
sprite lead 8x32 from "lead.pixels" (rest, sing)
  part who (a, b)
  part hat from "hat.pixels" (cap, bare)
"#;

const ACTORS: &str = "actor Big 32x32 sprite big {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
actor Wide 80x16 sprite wide {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
actor Tall 8x128 sprite tall {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
actor Lead 8x32 sprite lead {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
actor Dot 8x16 sprite dot {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
pool bigs: Big[11]
pool wides: Wide[2]
pool talls: Tall[2]
pool leads: Lead[2]
pool dots: Dot[9]
";

/// The first six stand just off each edge and the seventh shows a frame
/// its sheet does not draw, all adding nothing.
const SPAWNS: &str = "  spawn Big(pos: (80, 80), frame: big.undrawn) in bigs
  spawn Big(pos: (-32, 20)) in bigs
  spawn Big(pos: (20, -32)) in bigs
  spawn Big(pos: (160, 20)) in bigs
  spawn Big(pos: (20, 144)) in bigs
  spawn Dot(pos: (-8, 20)) in dots
  spawn Dot(pos: (20, -16)) in dots
  spawn Big(pos: (-40, -40), vel: (1.75, 1.5)) in bigs
  spawn Big(pos: (190, 160), vel: (-1.75, -1.5), flip: true) in bigs
  spawn Big(pos: (-33, 60), vel: (1.25, 0), frame: big.holes) in bigs
  spawn Big(pos: (150, -20), vel: (-0.75, 1.25), frame: big.holes, flip: true) in bigs
  spawn Big(pos: (50, 50), frame: big.ghost) in bigs
  spawn Big(pos: (60, 60), visible: false) in bigs
  spawn Wide(pos: (-90, 30), vel: (2.25, 0)) in wides
  spawn Wide(pos: (170, 100), vel: (-2.25, 0), flip: true) in wides
  spawn Tall(pos: (70, -130), vel: (0, 2.25)) in talls
  spawn Tall(pos: (150, 150), vel: (0, -2.25), flip: true) in talls
  spawn Lead(pos: (-4, -20), vel: (1.25, 1.25)) in leads
  spawn Lead(pos: (156, 130), vel: (-1.25, -1.25), frame: lead.sing, flip: true) in leads
  spawn Dot(pos: (-8, -16), vel: (1.25, 1.25)) in dots
  spawn Dot(pos: (160, 144), vel: (-1.25, -1.25), flip: true) in dots
  spawn Dot(pos: (-7.5, 128), vel: (0, 0.25)) in dots
  spawn Dot(pos: (-300, 400)) in dots
  spawn Dot(pos: (159.75, 143.75)) in dots
";

fn source(scene: &str, camera: bool) -> String {
    let step = if camera {
        "    camera = (camera.x + 0.75, camera.y + 1)\n"
    } else {
        ""
    };
    format!(
        "game O {{ target: dmg, edition: 1 }}\n{ASSETS}{ACTORS}scene Main {{\n{scene}{SPAWNS}  loop {{\n{step}    yield\n  }}\n}}\nstart Main\n"
    )
}

/// A coordinate as an OAM byte, `origin` its offset: 0 outside a byte.
fn byte(v: i32, origin: i32) -> u8 {
    u8::try_from(v + origin).unwrap_or(0)
}

/// Builds `source` and compares its shadow OAM with the interpreter's
/// table at each tick; `cycled`, the shown entries only, since a reversed
/// tick leaves hidden ones among them.
fn compare(name: &str, source: &str, cycled: bool) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("oam-table", name);
    let write = |file: &str, text: String| std::fs::write(work.join(file), text).unwrap();
    write(
        "big.pixels",
        sheet(32, 32, 3, |frame, col, row| {
            frame == 2 || (frame == 1 && matches!((col, row), (1, 0) | (0, 1) | (3, 1)))
        }),
    );
    write("dot.pixels", sheet(8, 16, 1, |_, _, _| false));
    write("wide.pixels", sheet(80, 16, 1, |_, _, _| false));
    write("tall.pixels", sheet(8, 128, 1, |_, _, _| false));
    write("lead.pixels", lead());
    write("hat.pixels", hat());

    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        &format!("{name}.ldh"),
        source,
    )]));
    let checked = ldh_check::check(parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let typed = checked.runnable().unwrap();
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = optimized(ldh_lower::lower_with_art(&checked, &sheets).expect("lowers"));
    let oam_at = lir.memory.symbol("wOAM").expect("a shadow OAM").address;
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();

    let mut interp = Interp::new(&checked).unwrap();
    let mut placement = Placement {
        sheets: art.images.clone(),
        ..Placement::default()
    };
    for p in &parts {
        placement.parts.insert(p.name.clone(), p.clone());
    }
    interp.set_placement(placement);

    let mut serve = Serve::start(&bin, &work, Some((&format!("oam-{name}"), &rom))).unwrap();
    let (mut steps, _) = Steps::start(&mut serve, &plan).unwrap();
    let oam: Vec<u16> = (oam_at..oam_at + OAM_BYTES).collect();
    let mut reads: Vec<u16> = oam.clone();
    reads.extend(VRAM..VRAM + VRAM_BYTES);
    let mut vram = Vec::new();
    let mut differ = String::new();
    let (mut full, mut clamped) = (0u32, 0u32);
    for t in 0..TICKS {
        interp.tick(&[]).unwrap();
        // Tile memory is read once, with the first tick's table.
        let asked = if t == 0 { &reads } else { &oam };
        let stop = steps
            .tick_writing(&mut serve, &plan, &[], &[], &[], asked)
            .unwrap();
        if t == 0 {
            vram = stop.reads[usize::from(OAM_BYTES)..].to_vec();
        }
        let got: Vec<&[u8]> = stop.reads[..usize::from(OAM_BYTES)]
            .chunks(4)
            .filter(|e| !cycled || e[0] != 0)
            .collect();
        let objects = interp.objects(&art);
        let want: Vec<_> = objects
            .iter()
            .filter(|o| !cycled || byte(o.y, 16) != 0)
            .collect();
        full += u32::from(objects.len() > 30);
        for (i, o) in want.iter().enumerate() {
            let attr = u8::from(o.flip_x) << 5 | u8::from(o.flip_y) << 6;
            let expected = [byte(o.y, 16), byte(o.x, 8), attr];
            clamped += u32::from(expected[0] == 0 || expected[1] == 0);
            let Some(e) = got.get(i) else {
                writeln!(differ, "tick {t} entry {i}: missing, {expected:?}").unwrap();
                continue;
            };
            if [e[0], e[1], e[3]] != expected {
                writeln!(
                    differ,
                    "tick {t} entry {i}: ROM (y, x, attr) {:?} interpreter {expected:?}",
                    [e[0], e[1], e[3]]
                )
                .unwrap();
            }
            let at = usize::from(e[2] & !1) * 16;
            for (half, tile) in o.tiles.iter().enumerate() {
                let shown = &vram[at + half * 16..at + half * 16 + 16];
                let blank = [0u8; 16];
                let meant: &[u8] = if tile.is_empty() { &blank } else { tile };
                if shown != meant {
                    writeln!(differ, "tick {t} entry {i}: tile {} differs", e[2]).unwrap();
                }
            }
        }
        for (i, e) in got.iter().enumerate().skip(want.len()) {
            if e[0] != 0 {
                writeln!(differ, "tick {t} entry {i}: past the table, {e:?}").unwrap();
            }
        }
        if differ.len() > 2000 {
            break;
        }
    }
    assert!(differ.is_empty(), "{differ}");
    assert!(full > 5, "the table fills on some ticks: {full}");
    assert!(clamped > 20, "some coordinates leave a byte: {clamped}");
}

/// M-cycles from `ObjActor` to `OamRest` in a game of one still actor of
/// `width` by `height`: one actor's whole entry in the table, and 7 M of
/// its caller's.
fn one_actor_m(width: u32, height: u32) -> Option<u64> {
    let bin = gbcli()?;
    let name = format!("cost-{width}x{height}");
    let work = workdir("oam-table", &name);
    std::fs::write(
        work.join("s.pixels"),
        sheet(width, height, 1, |_, _, _| false),
    )
    .unwrap();
    let source = format!(
        "game C {{ target: dmg, edition: 1 }}\nsprite s {width}x{height} from \"s.pixels\" (a)\n\
         actor A {width}x{height} sprite s {{}}\nscene Main {{\n  spawn A(pos: (40, 40))\n  \
         loop {{ yield }}\n}}\nstart Main\n"
    );
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cost.ldh", &source)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let sheets = ldh_assets::sheets(typed, &art, &[]);
    let lir = optimized(ldh_lower::lower_with_art(&checked, &sheets).expect("lowers"));
    let rom = build(&bin, &work, &name, &ldh_gb::emit(&lir).expect("emits"))?;
    let mut serve = Serve::start(&bin, &work, Some((&name, &rom))).unwrap();
    let run = serve
        .call(Op::Run(RunArgs {
            frames: Some(30),
            measure: Some(Box::new(RunMeasure {
                from: "ObjActor".into(),
                to: "OamRest".into(),
            })),
            ..RunArgs::default()
        }))
        .expect("runs its frames");
    Some(run.measure.expect("a measurement").m.max)
}

/// An object past the first costs at most 30 M-cycles (it was 54), and a
/// one-object sprite no more than the 292 M it did.
#[test]
#[ignore = "pre-release: builds two ROMs and measures them on gbcli (seconds)"]
fn prerelease_timing_an_object_costs_at_most_30_m_cycles() {
    let (Some(two), Some(eight)) = (one_actor_m(16, 16), one_actor_m(32, 32)) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let one = one_actor_m(8, 16).expect("built as the others were");
    assert!(
        (eight - two) <= 6 * 30,
        "per object {} M",
        (eight - two) / 6
    );
    assert!(one <= 292, "a one-object sprite: {one} M");
}

/// A frame 128 wide, past what gbcli converts (a line shows ten objects),
/// so made by hand on both sides as sprite_cycle_rom.rs makes its art:
/// near the right edge its far objects' X leaves a byte.
const BAR: &str = "game B { target: dmg, edition: 1 }
sprite bar 128x16 (a)
actor Bar 128x16 sprite bar {
  vel: vel2 = (0, 0)
  every frame { pos += vel }
}
scene Main {
  spawn Bar(pos: (100, 40), vel: (1.5, 0))
  spawn Bar(pos: (-20, 80), vel: (1.5, 0))
  loop { yield }
}
start Main
";

#[test]
#[ignore = "pre-release: builds a ROM and steps it 40 ticks (seconds)"]
fn prerelease_a_frame_wider_than_a_line_shows_keeps_its_far_objects_hidden() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("oam-table", "bar");
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("bar.ldh", BAR)]));
    let checked = ldh_check::check(parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let columns = 16u16;
    let sheet = SheetArt {
        name: "bar".into(),
        tiles: vec![0x55; usize::from(columns) * 32],
        width: 8 * columns,
        height: 16,
        frames: vec![
            (0..columns)
                .map(|c| ArtObject {
                    dx: 8 * c,
                    dy: 0,
                    tile: 2 * c,
                    flip_x: false,
                    flip_y: false,
                })
                .collect(),
        ],
    };
    let image = ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: "assets/sprites/bar.png".into(),
            label: "bar".into(),
            width: u32::from(columns),
            height: 2,
            tiles: u32::from(columns) * 2,
            frames: Some(1),
            objects: Some(u32::from(columns)),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: (0..u32::from(columns))
                .map(|c| {
                    Some(TileEntry {
                        index: c * 2,
                        flip: Default::default(),
                        palette: None,
                    })
                })
                .collect(),
            gbc: None,
        },
        data: sheet.tiles.clone(),
    };
    let art = Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("bar".to_owned(), image)]),
        fonts: BTreeMap::new(),
    };
    let lir = optimized(ldh_lower::lower_with_art(&checked, &[sheet]).expect("lowers"));
    let oam_at = lir.memory.symbol("wOAM").expect("a shadow OAM").address;
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let Some(rom) = build(&bin, &work, "bar", &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut interp = Interp::new(&checked).unwrap();
    let mut serve = Serve::start(&bin, &work, Some(("oam-bar", &rom))).unwrap();
    let (mut steps, _) = Steps::start(&mut serve, &plan).unwrap();
    let reads: Vec<u16> = (oam_at..oam_at + OAM_BYTES).collect();
    let mut past = 0;
    for t in 0..40 {
        interp.tick(&[]).unwrap();
        let want: Vec<[u8; 2]> = interp
            .object_positions(&art)
            .iter()
            .map(|&(x, y)| [byte(y, 16), byte(x, 8)])
            .collect();
        let stop = steps
            .tick_writing(&mut serve, &plan, &[], &[], &[], &reads)
            .unwrap();
        let got: Vec<[u8; 2]> = stop
            .reads
            .chunks(4)
            .take(want.len())
            .map(|e| [e[0], e[1]])
            .collect();
        past += want.iter().filter(|e| e[1] == 0).count();
        assert_eq!(got, want, "tick {t}");
    }
    assert!(past > 40, "objects past a byte: {past}");
}

#[test]
fn the_shadow_oam_matches_the_interpreter_byte_for_byte() {
    compare("plain", &source("", false), false);
}

#[test]
#[ignore = "pre-release: builds a ROM and steps it 130 ticks (seconds)"]
fn prerelease_the_shadow_oam_under_a_moving_camera_matches() {
    compare("camera", &source("", true), false);
}

#[test]
#[ignore = "pre-release: builds a ROM and steps it 130 ticks (seconds)"]
fn prerelease_a_cycled_scenes_shadow_oam_matches() {
    compare("cycle", &source("  sprites cycle keep Dot\n", true), true);
}
