//! `stamp(c, s, frame, x, y)` on the cartridge agrees with the interpreter
//! (04 §7 ▸ Canvases, Revision 1860; leaf bclJUH): the canvases' `sum`
//! and `dirty` in every record, with the sprite art made by hand on both
//! sides (no conversion runs), so the ROM's merge of a frame's rows into
//! the buffer and the interpreter's pixels by `frame_objects` are the
//! two things compared. The emitter's tables are held without gbcli.

use std::collections::BTreeMap;

use gbcli_protocol::{Flip, ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, Placement, TraceShape};
use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::{build, optimized};
use crate::support::{gbcli, workdir};

/// A sprite sheet of `frames` frames of `cols` by `rows` 8x16 objects,
/// laid across as gbcli lays them out, each object its own two tiles of
/// varied data (every shade, and clear pixels among them); `flips` gives
/// each object's flip in order, frame by frame, rows then columns.
fn sheet(name: &str, frames: u32, cols: u32, rows: u32, flips: &[Flip]) -> ConvertedImage {
    let objects = frames * cols * rows;
    let data: Vec<u8> = (0..objects * 32)
        .map(|i| {
            let i = i + name.len() as u32 * 11;
            let lo = (i.wrapping_mul(73) ^ (i >> 2).wrapping_mul(29)) as u8;
            let hi = (i.wrapping_mul(151) ^ (i >> 1).wrapping_mul(7)) as u8;
            if i.is_multiple_of(2) {
                lo & (lo >> 1 | 0x81)
            } else {
                hi & (hi << 1 | 0x03)
            }
        })
        .collect();
    let across = frames * cols;
    let mut tile_map = Vec::new();
    for r in 0..rows {
        for c in 0..across {
            let (f, col) = (c / cols, c % cols);
            let n = f * cols * rows + r * cols + col;
            tile_map.push(Some(TileEntry {
                index: n * 2,
                flip: flips.get(n as usize).copied().unwrap_or_default(),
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

fn art() -> Art {
    // `brush` 8x8 declared: its frame is an 8x16 object, half padding.
    // `big` 16x24 declared: 2 by 2 objects (16x32), flipped three ways.
    let images = BTreeMap::from([
        (
            "brush".to_owned(),
            sheet("brush", 2, 1, 1, &[Flip::default(), Flip::X]),
        ),
        (
            "big".to_owned(),
            sheet(
                "big",
                1,
                2,
                2,
                &[Flip::default(), Flip::X, Flip::Y, Flip::Xy],
            ),
        ),
    ]);
    Art {
        images,
        ..Art::default()
    }
}

const GAME: &str = "game G { target: dmg, edition: 1 }
canvas pad 32x24
sprite brush 8x8 (tip, wide)
sprite big 16x24 (a)
";

fn checked_of(source: &str) -> ldh_check::Checked<'static> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("stamp.ldh", source)]));
    let checked = ldh_check::check(parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    checked
}

fn lowered(source: &str) -> ldh_ir::lir::Program {
    let checked = checked_of(source);
    let sheets = ldh_assets::sheets(checked.runnable().unwrap(), &art(), &[]);
    optimized(ldh_lower::lower_with_art(&checked, &sheets).expect("lowers"))
}

#[test]
fn a_stamping_program_emits_the_kernel_and_the_table_and_one_that_does_not_neither() {
    let asm = ldh_gb::emit(&lowered(&format!(
        "{GAME}scene S {{\n  stamp(pad, brush, 1, 3, 5)\n  loop {{ yield }}\n}}\nstart S\n"
    )))
    .expect("emits");
    for want in [
        "CanvasStamp::",
        "CvStampRow:",
        "StampSheets:",
        "StampSheet_1:",
        "StampFrame_1_1:",
        "call CanvasStamp",
        "wStCur",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
    // Sprites are numbered by name: `big` (0) is never stamped, so its
    // sheet is a zero word and no data.
    assert!(!asm.contains("StampSheet_0:"));
    let plain = ldh_gb::emit(&lowered(&format!(
        "{GAME}scene S {{\n  plot(pad, 1, 2, 3)\n  loop {{ yield }}\n}}\nstart S\n"
    )))
    .expect("emits");
    for no in ["CanvasStamp", "StampSheets", "wStCur", "CvStampRow"] {
        assert!(
            !plain.contains(no),
            "`{no}` in a program that stamps nothing"
        );
    }
}

/// The interpreter's records and the ROM's of `source` over `ticks`, which
/// must agree on every compared field; None when gbcli is not here.
fn agree(name: &str, source: &str, ticks: u32) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("stamp-rom", name);
    let checked = checked_of(source);
    let art = art();
    let sheets = ldh_assets::sheets(checked.runnable().unwrap(), &art, &[]);
    let lir = optimized(ldh_lower::lower_with_art(&checked, &sheets).expect("lowers"));
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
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
        interp.tick(&[]).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        records.push(interp.record());
    }
    let sums: Vec<u64> = records
        .iter()
        .map(|r| r.canvases.as_ref().expect("a canvas")["pad"].sum as u64)
        .collect();
    assert!(
        sums.windows(2).any(|w| w[0] != w[1]),
        "{name}: the stamps changed nothing: {sums:?}"
    );
    let mut serve = Serve::start(&bin, &work, Some((&format!("stamp-{name}"), &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let rom_records = run_rom(&mut serve, &plan, &input).unwrap();
    let v = compare(&records, &rom_records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    assert!(v.agrees(), "{name}: {v}");
}

/// Aligned and unaligned x, a flipped frame, a sprite two objects wide and
/// tall with flips, a stamp clipped at the right and the bottom edge, one
/// wholly outside, a frame number held in a variable, and a stamp over
/// drawn pixels: shade 0 must leave them.
#[test]
fn stamps_agree_with_the_interpreter() {
    agree(
        "stamps",
        &format!(
            "{GAME}var f: u8 = 1\nscene S {{\n  fill(pad, 2)\n  hline(pad, 0, 31, 8, 3)\n  stamp(pad, brush, 0, 3, 5)\n  stamp(pad, brush, f, 8, 0)\n  stamp(pad, big, 0, 10, 2)\n  stamp(pad, brush, 1, 28, 20)\n  stamp(pad, brush, 0, 255, 255)\n  stamp(pad, big, 0, 20, 14)\n  stamp(pad, brush, 0, 0, 0)\n  wait 1\n  f = 0\n  stamp(pad, brush, f, 5, 9)\n  stamp(pad, brush, 0, 5, 9)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        4,
    );
}
