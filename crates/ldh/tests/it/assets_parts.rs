//! Sprite parts composed at build time (09 ▸ Sprite parts, Revisions 25 to
//! 27; 04 §7 ▸ Sprite parts, Revision 168; leaf 1gx7cK): ldh-assets sends
//! each later part's sheet to gbcli as a sheet of its own, then draws
//! every frame under every look, keeps each distinct composed unit once,
//! gives the slots the frames' cells share, and for each slot the index
//! from the look to its unit. The composition is tested on small cells
//! without gbcli, and on the music app's art with gbcli against the
//! figures `python3 -I scripts/creature_art.py check examples/music/art`
//! measured (09 ▸ Sprite parts, 2026-11-14).

use std::fs;
use std::path::{Path, PathBuf};

use ldh_assets::parts::{Sheets, Unit, compose};
use ldh_ir::lir::PartsArt;

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

/// A unit whose every pixel is `c`, or whose pixel `at` alone is.
fn solid(c: u8) -> Option<Unit> {
    Some([c; 128])
}

fn dot(at: usize, c: u8) -> Option<Unit> {
    let mut u = [0; 128];
    u[at] = c;
    Some(u)
}

/// A sprite whose parts are `who` (the sheet's rows) and `hat`.
fn sheets(
    width: u16,
    variants: &[u16],
    base: Vec<Vec<Vec<Option<Unit>>>>,
    later: Vec<Vec<Vec<Vec<Option<Unit>>>>>,
) -> Sheets {
    Sheets {
        name: "lead".into(),
        width,
        height: 16,
        variants: variants.to_vec(),
        base,
        later,
    }
}

fn units_of(a: &PartsArt) -> usize {
    a.unit_count()
}

/// Frames whose own unit at a position is the same for every first-part
/// variant share its slot; a column that differs takes a slot of its own.
#[test]
fn frames_share_a_slot_where_their_column_is_the_same() {
    // 8x16 frames: one position. who 0: frames A, A; who 1: B, C.
    let s = sheets(
        8,
        &[2],
        vec![
            vec![vec![solid(1)], vec![solid(1)]],
            vec![vec![solid(2)], vec![solid(3)]],
        ],
        vec![],
    );
    let a = compose(&s).unwrap();
    assert_eq!(a.slots.len(), 2);
    assert_ne!(a.frames[0][0].slot, a.frames[1][0].slot);
    // who 1: B, B: one column, one slot.
    let s = sheets(
        8,
        &[2],
        vec![
            vec![vec![solid(1)], vec![solid(1)]],
            vec![vec![solid(2)], vec![solid(2)]],
        ],
        vec![],
    );
    let a = compose(&s).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!(a.frames[0][0].slot, a.frames[1][0].slot);
    assert_eq!(units_of(&a), 2);
}

/// A later part's painted pixel replaces the picture's and its clear one
/// leaves it; the entries run mixed radix in declaration order, the first
/// part most significant, and a unit two looks compose alike is kept
/// once.
#[test]
fn a_later_part_draws_over_the_frame_and_the_index_finds_each_look() {
    // who 0: A (1s), who 1: B (2s); hat 0 clear, hat 1 paints pixel 0 in 3.
    let s = sheets(
        8,
        &[2, 2],
        vec![vec![vec![solid(1)]], vec![vec![solid(2)]]],
        vec![vec![
            vec![vec![None], vec![dot(0, 3)]],
            vec![vec![None], vec![dot(0, 3)]],
        ]],
    );
    let a = compose(&s).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!(a.slots[0].mask, 0b11);
    assert_eq!(a.slots[0].entries.len(), 4);
    assert_eq!(units_of(&a), 4);
    let shown = |look: &[u16]| a.unit(a.entry(0, look).unwrap()).to_vec();
    // Pixel 0 is bit 7 of the top tile's row 0: index 3 sets both planes.
    assert_eq!(shown(&[1, 1])[0] & 0x80, 0x80);
    assert_eq!(shown(&[1, 1])[1] & 0x80, 0x80);
    // B elsewhere: index 2, the high plane alone.
    assert_eq!(
        (shown(&[1, 1])[0] & 0x40, shown(&[1, 1])[1] & 0x40),
        (0, 0x40)
    );
    assert_eq!(shown(&[1, 0]), encode(&[2; 128]));
    assert_eq!(shown(&[0, 0]), encode(&[1; 128]));
    // Hat 1 over A twice (two hats alike) is one unit.
    let s = sheets(
        8,
        &[1, 3],
        vec![vec![vec![solid(1)]]],
        vec![vec![vec![vec![None], vec![dot(0, 3)], vec![dot(0, 3)]]]],
    );
    let a = compose(&s).unwrap();
    assert_eq!(units_of(&a), 2);
    assert_eq!(a.entry(0, &[0, 1]), a.entry(0, &[0, 2]));
}

/// A cell no look paints takes no slot and its frame no object; a slot
/// only a later part paints is blank under that part's clear variant; a
/// later part that paints nowhere at a position is left out of its
/// slot's mask, which the first part is always in.
#[test]
fn blank_cells_take_no_slot_and_a_part_draws_only_where_it_paints() {
    // 16x16 frames: positions 0 and 1. The base paints position 0 alone.
    let base = vec![vec![vec![solid(1), None]]];
    let a = compose(&sheets(16, &[1], base.clone(), vec![])).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!(a.frames[0].len(), 1);
    assert_eq!((a.frames[0][0].dx, a.frames[0][0].dy), (0, 0));
    // A hat painting position 1 only, in its variant 1.
    let hat = vec![vec![vec![vec![None, None], vec![None, dot(5, 2)]]]];
    let a = compose(&sheets(16, &[1, 2], base, hat)).unwrap();
    assert_eq!(a.slots.len(), 2);
    assert_eq!(
        a.slots[0].mask, 0b01,
        "the hat paints nothing at position 0"
    );
    assert_eq!(a.slots[0].entries.len(), 1);
    assert_eq!(a.slots[1].mask, 0b11);
    assert_eq!(a.entry(1, &[0, 0]), None);
    assert!(a.entry(1, &[0, 1]).is_some());
    assert_eq!(a.frames[0][1].dx, 8);
    // Two tiles a slot a part draws in: who in both, the hat in one.
    assert_eq!((a.part_tiles(0), a.part_tiles(1)), (4, 2));
}

/// A part's sheet must hold one row for each first-part variant and one
/// column for each of its own.
#[test]
fn a_part_sheet_of_the_wrong_size_is_refused() {
    let s = sheets(
        8,
        &[2, 2],
        vec![vec![vec![solid(1)]], vec![vec![solid(2)]]],
        vec![vec![vec![vec![None], vec![dot(0, 3)]]]],
    );
    let e = compose(&s).unwrap_err();
    assert!(e.contains("lead"), "{e}");
}

/// The 2bpp of a unit's 128 color indices, as gbcli writes it.
fn encode(px: &[u8; 128]) -> Vec<u8> {
    let mut out = Vec::new();
    for row in px.chunks(8) {
        let (mut lo, mut hi) = (0u8, 0u8);
        for (x, &c) in row.iter().enumerate() {
            lo |= (c & 1) << (7 - x);
            hi |= ((c >> 1) & 1) << (7 - x);
        }
        out.push(lo);
        out.push(hi);
    }
    out
}

const ART: &str = "../ldh-interp/tests/it/music_app/art";

fn art(file: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(ART)
        .join(file)
        .display()
        .to_string()
}

fn family(sprite: &str, sheet: &str, who: &str, hats: &str) -> String {
    format!(
        "sprite {sprite} 32x32 from \"{}\" (rest, sing, change)\n  part who ({who})\n  part hat from \"{}\" ({hats})\n  part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n",
        art(&format!("{sheet}.png")),
        art(&format!("{sheet}-hats.png")),
        art(&format!("{sheet}-tricks.png")),
    )
}

fn music_src() -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{}{}{}scene S {{\n  wait 1\n}}\nstart S\n",
        family(
            "lead",
            "pulse",
            "froggy, amelia, sophia, breadcat, huggy, zoey",
            "eighth, quarter, half"
        ),
        family(
            "bass",
            "wave",
            "floppy, cinnamon, snowy, sunny, beijo",
            "triangle, saw, round, square"
        ),
        family(
            "drums",
            "noise",
            "stripey, chocolate, jizo, ketchup",
            "hiss, buzz"
        ),
    )
}

/// A later part goes to gbcli as a sheet of its own, under the sprite's
/// frame size, its file the part's `from`; the first part, the sheet's
/// rows, sends none.
#[test]
fn a_later_parts_sheet_is_sent_as_its_own_image() {
    let src = "game G { target: dmg, edition: 1 }\n\
               sprite lead 16x16 from \"lead.png\" (rest, sing)\n  part who (a, b)\n  part hat from \"art/hats.png\" (x, y, z)\n\
               scene S {\n  wait 1\n}\nstart S\n";
    let p = plan_of(src, "game");
    let images: Vec<(&str, &str)> = p
        .manifest
        .images
        .iter()
        .map(|i| (i.image.as_str(), i.file.as_str()))
        .collect();
    assert_eq!(
        images,
        [
            ("sprites/lead.16x16.png", "game/lead.png"),
            ("sprites/leadhat.16x16.png", "game/art/hats.png"),
        ]
    );
    assert_eq!(p.images[1].name, "lead.hat");
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assets-parts")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The music app's three family sheets, composed: the units, slots and
/// index entries creature_art.py counts, and each part's stream count
/// (04 §7 Revision 168's 40, 24, 40 and 24, 4, 24 after the 2026-11-21
/// pulse-art redraw).
#[test]
fn the_music_apps_parts_compose_to_the_measured_store() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = music_src();
    let parses = vec![ldh_syntax::check("g.ldh", &src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let program = checked.runnable().expect("accepted");
    let plan = ldh_assets::plan(program, Path::new("."));
    let converted = ldh_assets::convert(&gbcli, &plan, &scratch("music")).expect("converts");
    let parts = ldh_assets::parts::parts(program, &converted).expect("composes");
    let figures: Vec<(&str, usize, usize, usize, [u32; 3])> = parts
        .iter()
        .map(|a| {
            let entries = a.slots.iter().map(|s| s.entries.len()).sum();
            let tiles = [a.part_tiles(0), a.part_tiles(1), a.part_tiles(2)];
            (
                a.name.as_str(),
                a.unit_count(),
                a.slots.len(),
                entries,
                tiles,
            )
        })
        .collect();
    assert_eq!(
        figures,
        [
            ("lead", 373, 20, 1584, [40, 24, 40]),
            ("bass", 270, 12, 540, [24, 4, 24]),
            ("drums", 180, 12, 336, [24, 4, 24]),
        ]
    );
    // Three poses, each a frame of slot objects.
    assert_eq!(parts[0].frames.len(), 3);
}
