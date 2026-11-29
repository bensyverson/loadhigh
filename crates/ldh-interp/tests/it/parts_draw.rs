//! A parted sprite drawn (04 §7 ▸ Sprite parts; question 783 (a), leaf
//! 1gx7cK): its frame is its slot objects, each showing the unit
//! `PartsArt::entry` gives under the look its tiles were loaded at, a
//! blank entry still an object; a scene start loads every slot under the
//! look, an assignment behind the implicit cut writes them at once, and
//! one in a scene that holds the sprite lands its part's slots tile by
//! unit at the stream's share (dmg: 4 units a tick, 8 tiles, with nothing
//! else written), so the screen shows the new look as the tiles land. A grid
//! sheet's frames are read across, then down.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Framebuffer, Interp, Placement};
use ldh_ir::lir::{PartSlot, PartsArt, SlotObject};

use crate::support::{check, parse_clean};

/// One 8x16 unit whose every pixel is color index `c`.
fn unit(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(16)
}

const HEAD: &str = "game G { target: dmg, edition: 1 }\n\
     sprite lead 8x80 (rest) part who (a, b) part hat from \"h.png\" (bare, wide)\n\
     actor Singer 8x80 sprite lead { }\n";

/// `lead`: five slots down the frame. Slot 0 holds both parts: (a, bare)
/// shows unit 0 (index 1), (a, wide) and (b, wide) unit 1 (index 2), (b,
/// bare) unit 2 (index 3). Slots 1 to 3 hold `who`: a unit 0, b unit 2.
/// Slot 4 holds `who`: blank under a, unit 2 under b.
fn lead() -> PartsArt {
    let who = |a: Option<u16>| PartSlot {
        mask: 1,
        entries: vec![a, Some(2)],
    };
    PartsArt {
        name: "lead".into(),
        width: 8,
        height: 80,
        variants: vec![2, 2],
        units: [unit(1), unit(2), unit(3)].concat(),
        slots: vec![
            PartSlot {
                mask: 0b11,
                entries: vec![Some(0), Some(1), Some(2), Some(1)],
            },
            who(Some(0)),
            who(Some(0)),
            who(Some(0)),
            who(None),
        ],
        frames: vec![
            (0..5)
                .map(|s| SlotObject {
                    dx: 0,
                    dy: 16 * s,
                    slot: s,
                })
                .collect(),
        ],
    }
}

fn placement() -> Placement {
    let art = lead();
    let mut p = Placement::default();
    p.part_tiles
        .insert(("lead".into(), "who".into()), art.part_tiles(0));
    p.part_tiles
        .insert(("lead".into(), "hat".into()), art.part_tiles(1));
    p.holds.insert(("A".into(), "lead".into()));
    p.parts.insert("lead".into(), art);
    p
}

/// The frame after each tick of `src` after the head.
fn frames(src: &str, ticks: u32, placement: Placement, art: &Art) -> Vec<Framebuffer> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    i.set_placement(placement);
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
            i.frame(art)
        })
        .collect()
}

/// Each 8x8 tile's shade down the sprite's column at (0, 0): ten tiles.
fn column(f: &Framebuffer) -> Vec<u8> {
    (0..10).map(|t| f.shade(0, t * 8)).collect()
}

/// A scene that spawns a Singer at (0, 0) and, a tick later, runs `body`.
fn scene(body: &str) -> String {
    format!(
        "scene A {{\n  spawn Singer\n  wait 1\n{body}  wait 40\n}}\nscene B {{\n  wait 40\n}}\nstart A\n"
    )
}

/// At power-on every part is in its first variant: (a, bare) shows index
/// 1 in slots 0 to 3 and slot 4 blank.
#[test]
fn a_parted_sprite_draws_its_power_on_look() {
    let fs = frames(&scene(""), 2, placement(), &Art::default());
    assert_eq!(column(&fs[1]), vec![1, 1, 1, 1, 1, 1, 1, 1, 0, 0]);
}

/// An assignment behind the scene start's implicit cut writes the slots
/// at once.
#[test]
fn a_part_assigned_behind_the_implicit_cut_shows_at_once() {
    let src =
        "scene A {\n  spawn Singer\n  lead.who = .b\n  lead.hat = .wide\n  wait 40\n}\nstart A\n";
    let fs = frames(src, 1, placement(), &Art::default());
    assert_eq!(column(&fs[0]), vec![2, 2, 3, 3, 3, 3, 3, 3, 3, 3]);
}

/// `who`'s ten tiles stream a unit (a slot's two tiles) at a time, one
/// unit a tick (the cap): after the assignment's tick slot 0 shows b and
/// slots 1 to 4 are still (a, bare); a tick later slots 0 and 1 show b. A
/// slot never lands with one tile new and the other old.
#[test]
fn a_part_assigned_mid_scene_shows_as_its_tiles_land() {
    let fs = frames(&scene("  lead.who = .b\n"), 3, placement(), &Art::default());
    assert_eq!(column(&fs[0]), vec![1, 1, 1, 1, 1, 1, 1, 1, 0, 0]);
    assert_eq!(column(&fs[1]), vec![3, 3, 1, 1, 1, 1, 1, 1, 0, 0]);
    assert_eq!(column(&fs[2]), vec![3, 3, 3, 3, 1, 1, 1, 1, 0, 0]);
}

/// A later part's slots land with the whole look: `hat` streams slot 0
/// alone, under (a, wide).
#[test]
fn a_later_part_streams_only_its_slots() {
    let fs = frames(
        &scene("  lead.hat = .wide\n"),
        2,
        placement(),
        &Art::default(),
    );
    assert_eq!(column(&fs[1]), vec![2, 2, 1, 1, 1, 1, 1, 1, 0, 0]);
}

/// A cut loads every slot under the look the sprite has, whatever waited.
#[test]
fn a_cut_loads_every_slot_under_the_look() {
    let src = "scene A {\n  spawn Singer\n  wait 1\n  lead.who = .b\n  goto C\n}\n\
               scene C {\n  spawn Singer\n  wait 40\n}\nstart A\n";
    let mut p = placement();
    p.holds.insert(("C".into(), "lead".into()));
    let fs = frames(src, 4, p, &Art::default());
    assert_eq!(column(&fs[3]), vec![3, 3, 3, 3, 3, 3, 3, 3, 3, 3]);
}

/// A blank entry is still an object: eight Singers of five objects fill
/// the 40-object table, so the ninth draws nothing even
/// though its slot 4 is blank and would fit its four painted ones.
#[test]
fn a_blank_entry_is_still_an_object() {
    let spawns: String = (0..9)
        .map(|k| format!("  spawn Singer(pos: ({}, 0)) in singers\n", 10 * k))
        .collect();
    let src = format!("pool singers: Singer[9]\nscene A {{\n{spawns}  wait 40\n}}\nstart A\n");
    let fs = frames(&src, 2, placement(), &Art::default());
    assert_eq!(fs[1].shade(70, 0), 1, "the eighth Singer is drawn");
    assert_eq!(fs[1].shade(80, 0), 0, "the ninth is past the table");
}

/// A sheet two frames across and two down, its four 8x16 units at tile
/// indices 0, 2, 4 and 6: frame `d`, the fourth, is the bottom right.
#[test]
fn a_grid_sheets_frame_is_read_across_then_down() {
    let entry = |index: u32| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    let hero = ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: "assets/sprites/hero.png".into(),
            label: "Hero".into(),
            width: 2,
            height: 4,
            tiles: 8,
            frames: Some(4),
            objects: Some(1),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: vec![entry(0), entry(2), entry(4), entry(6)],
            gbc: None,
        },
        data: [unit(1), unit(2), unit(3), unit(1)].concat(),
    };
    let art = Art {
        images: BTreeMap::from([("hero".to_owned(), hero)]),
        ..Art::default()
    };
    let src = "game G { target: dmg, edition: 1 }\n\
               sprite hero 8x16 (a, b, c, d)\nactor Hero 8x16 sprite hero { }\npool heroes: Hero[2]\n\
               scene A {\n  spawn Hero(frame: hero.c) in heroes\n  spawn Hero(pos: (16, 0), frame: hero.b) in heroes\n  wait 40\n}\nstart A\n";
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    i.tick(&[]).unwrap();
    let f = i.frame(&art);
    assert_eq!((f.shade(0, 0), f.shade(16, 0)), (3, 2));
}
