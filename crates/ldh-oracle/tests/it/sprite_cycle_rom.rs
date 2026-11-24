//! `sprites cycle` on the ROM (question 875; 04 §7 ▸ Sprites): a cycled
//! scene with more objects than a line shows and than the table holds,
//! whose order turns over its sweeps, agrees with the interpreter object
//! for object, entry by entry, at every tick, through a `goto` that
//! resets the cycle; and its trace agrees. The trace carries no OAM, so
//! the shadow OAM is read at each tick's stop (ldh-gb sprites.asm ▸
//! CycleOrder writes a reversed tick downward from the table's top, the
//! entries between hidden at Y 0, which no line counts: the visible
//! entries in order are the comparison). Art is made by hand on both sides,
//! so no conversion runs; positions, not pixels, are compared.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, Placement, TraceShape};
use ldh_ir::Input;
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Steps, Symbols, run_rom};

use crate::built_roms::{build, optimized};
use crate::support::{gbcli, workdir};

/// Line 40: 12 dots and 8 two-object wides (28 objects); line 80: 12
/// dots; a kept two-object ship: 42 objects, past the table's 40. `goto
/// Again` at tick 37.
const SOURCE: &str = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
sprite wide 16x16 (a)
sprite ship 16x16 (a)
actor Dot 8x16 sprite dot {
  loop { yield }
}
actor Wide 16x16 sprite wide {
  loop { yield }
}
actor Ship 16x16 sprite ship {
  loop { yield }
}
pool dots: Dot[24]
pool wides: Wide[8]
scene First {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 120))
  for i in 0..12 {
    spawn Dot(pos: ((i * 12) as px, 40)) in dots
    spawn Dot(pos: ((i * 12 + 4) as px, 80)) in dots
  }
  for i in 0..8 {
    spawn Wide(pos: ((i * 18) as px, 40)) in wides
  }
  wait 37
  goto Again
}
scene Again {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 120))
  for i in 0..12 {
    spawn Dot(pos: ((i * 12) as px, 40)) in dots
    spawn Dot(pos: ((i * 12 + 4) as px, 80)) in dots
  }
  for i in 0..8 {
    spawn Wide(pos: ((i * 18) as px, 40)) in wides
  }
  loop { yield }
}
start First
";

const TICKS: u32 = 90;
/// Sheets by name and their columns of 8x16 objects.
const SHEETS: [(&str, u16); 3] = [("dot", 1), ("wide", 2), ("ship", 2)];

fn lowering_art() -> Vec<SheetArt> {
    SHEETS
        .iter()
        .map(|&(name, cols)| SheetArt {
            name: name.into(),
            tiles: vec![0x55; usize::from(cols) * 32],
            width: 8 * cols,
            height: 16,
            frames: vec![
                (0..cols)
                    .map(|c| ArtObject {
                        dx: 8 * c,
                        dy: 0,
                        tile: 2 * c,
                        flip_x: false,
                        flip_y: false,
                    })
                    .collect(),
            ],
        })
        .collect()
}

fn interp_art() -> Art {
    let image = |name: &str, cols: u32| ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: format!("assets/sprites/{name}.png"),
            label: name.to_owned(),
            width: cols,
            height: 2,
            tiles: cols * 2,
            frames: Some(1),
            objects: Some(cols),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: (0..cols)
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
        data: vec![0x55; cols as usize * 32],
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: SHEETS
            .iter()
            .map(|&(n, c)| (n.to_owned(), image(n, u32::from(c))))
            .collect::<BTreeMap<_, _>>(),
        fonts: BTreeMap::new(),
    }
}

/// The visible entries of a shadow OAM, as screen positions in order.
fn visible(oam: &[u8]) -> Vec<(i32, i32)> {
    oam.chunks(4)
        .filter(|e| e[0] != 0)
        .map(|e| (i32::from(e[1]) - 8, i32::from(e[0]) - 16))
        .collect()
}

#[test]
fn a_cycled_scene_over_the_table_agrees_with_the_interpreter_entry_by_entry() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("sprite-cycle", "rom");
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cycle.ldh", SOURCE)]));
    let checked = ldh_check::check(parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let lir = optimized(ldh_lower::lower_with_art(&checked, &lowering_art()).expect("lowers"));
    assert!(lir.scenes.iter().all(|s| s.cycle.is_some()));
    let oam_at = lir.memory.symbol("wOAM").expect("a shadow OAM").address;
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let Some(rom) = build(&bin, &work, "cycle", &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();

    let art = interp_art();
    let mut interp = Interp::new(&checked).unwrap();
    let mut shape = TraceShape::from_layout(&layout);
    shape.lines = shape.display;
    interp.set_shape(shape);
    interp.set_placement(Placement {
        sheets: art.images.clone(),
        ..Placement::default()
    });
    let mut serve = Serve::start(&bin, &work, Some(("cycle-oam", &rom))).unwrap();
    let (mut steps, _) = Steps::start(&mut serve, &plan).unwrap();
    let reads: Vec<u16> = (0..160).map(|i| oam_at + i).collect();
    let mut differ = Vec::new();
    let mut orders = std::collections::BTreeSet::new();
    let mut records = Vec::new();
    for t in 0..TICKS {
        interp.tick(&[]).unwrap();
        records.push(interp.record());
        let want = interp.object_positions(&art);
        let stop = steps
            .tick_writing(&mut serve, &plan, &[], &[], &[], &reads)
            .unwrap();
        let got = visible(&stop.reads);
        if got != want {
            differ.push(format!("tick {t}:\n  rom    {got:?}\n  interp {want:?}"));
        }
        orders.insert(want);
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
    assert!(
        orders.len() > 8,
        "the order turns over: {} orders",
        orders.len()
    );

    let mut serve = Serve::start(&bin, &work, Some(("cycle-trace", &rom))).unwrap();
    let input = Input {
        ticks: TICKS,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let rom_records = run_rom(&mut serve, &plan, &input).unwrap();
    let v = compare(&records, &rom_records, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
}
