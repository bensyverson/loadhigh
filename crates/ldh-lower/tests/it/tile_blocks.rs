//! Leaf Nl77o3: on the DMG the objects and the background each have a tile
//! block of their own. Objects read `$8000`-based ids (0 to 127 at
//! `$8000-$87FF`); the background is addressed with LCDC bit 4 clear, ids
//! 128 to 255 at `$8800` and ids 0 to 127 at `$9000`, so 128 object tiles
//! and 256 background tiles are resident at once (06 ▸ Memory layout ▸
//! VRAM, Revision 1927). The lowering numbers the two apart: sprites from
//! object tile 0, the background past the blank tile, the font, the maps'
//! tilesets, the pictures and the canvases.

use ldh_ir::lir::{self, ArtObject};
use ldh_lower::HostArt;

use crate::support::lower_text;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// A tileset of `kinds` kinds, a map of it and a scene that shows the map
/// and spawns an actor of the sprite `dot`.
fn source(kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("k{k}")).collect();
    format!(
        "{GAME}sprite dot 8x16 (d)\ntiles ts ({})\n\
         map stage cell 8 legend {{ '.': k0, 'a': k{} }} \"\"\"\n.a\n\"\"\"\n\
         actor B 8x16 sprite dot {{\n  every frame {{ pos.x += 1 }}\n}}\n\
         scene S {{\n  map stage\n  spawn B(pos: (8, 16))\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", "),
        kinds - 1
    )
}

fn sheet(tiles: usize) -> lir::SheetArt {
    lir::SheetArt {
        name: "dot".into(),
        tiles: (0..tiles * 16).map(|i| i as u8).collect(),
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }
}

fn lowered(text: &str, sheets: &[lir::SheetArt]) -> Result<lir::Program, ldh_lower::LowerError> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    ldh_lower::lower_with_host(
        &c,
        &HostArt {
            sheets,
            ..HostArt::default()
        },
    )
}

#[test]
fn a_stage_map_of_163_kinds_builds_beside_128_sprite_tiles() {
    let p = lowered(&source(163), &[sheet(128)]).expect("lowers");
    let s = p.sprites.as_ref().expect("sprites");
    assert_eq!(s.first_tile, 0, "objects start at their block's tile 0");
    assert_eq!(s.tiles.len(), 128 * 16);
    let m = &p.maps[0];
    assert_eq!(m.first_tile, 1, "the background starts past the blank tile");
    assert_eq!(usize::from(m.first_tile) + 163, 164);
}

#[test]
fn the_background_has_all_256_ids_beside_128_sprite_tiles() {
    // Tile 0 stays blank: 255 kinds fill ids 1 to 255.
    let p = lowered(&source(255), &[sheet(128)]).expect("lowers");
    assert_eq!(p.maps[0].first_tile, 1);
    let e = lowered(&source(256), &[sheet(128)])
        .unwrap_err()
        .to_string();
    assert!(e.contains("past the 256 one background map indexes"), "{e}");
}

#[test]
fn object_tiles_do_not_move_the_backgrounds_numbers() {
    let without = lowered(&source(40), &[]).expect("lowers");
    let with = lowered(&source(40), &[sheet(64)]).expect("lowers");
    assert_eq!(without.maps[0].first_tile, with.maps[0].first_tile);
    assert_eq!(with.sprites.as_ref().unwrap().first_tile, 0);
}

#[test]
fn a_sheets_object_ids_are_its_blocks_from_tile_0() {
    let text = format!(
        "{GAME}sprite dot 8x16 (d)\nsprite dash 8x16 (d)\n\
         actor B 8x16 sprite dot {{ }}\nactor C 8x16 sprite dash {{ }}\n\
         scene S {{\n  spawn B(pos: (8, 16))\n  spawn C(pos: (16, 16))\n  text \"AB\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let mut dash = sheet(4);
    dash.name = "dash".into();
    let p = lowered(&text, &[sheet(4), dash]).expect("lowers");
    assert_eq!(p.font.len(), 2, "the font takes background ids 1 and 2");
    let s = p.sprites.unwrap();
    assert_eq!(s.first_tile, 0, "the font's glyphs are no object's concern");
    let first = |i: usize| s.sheets[i].frames[0][0].tile;
    assert_eq!((first(0), first(1)), (0, 4));
}

#[test]
fn more_than_128_sprite_tiles_share_ids_128_up_while_the_background_stays_below() {
    // 130 sprite tiles: object ids 128 and 129 are the background's, so
    // the background (blank + 100 kinds = ids 0 to 100) must stay under 128.
    let p = lowered(&source(100), &[sheet(130)]).expect("lowers");
    assert_eq!(p.sprites.as_ref().unwrap().tiles.len(), 130 * 16);
    let e = lowered(&source(130), &[sheet(130)])
        .unwrap_err()
        .to_string();
    assert!(e.contains("past the 128 the object block holds"), "{e}");
    assert!(e.contains("background"), "{e}");
}

#[test]
fn sprite_tiles_past_256_are_refused_by_name_whatever_the_background_holds() {
    let e = lowered(&source(4), &[sheet(258)]).unwrap_err().to_string();
    assert!(e.contains("sprite tiles past the 256"), "{e}");
    assert!(e.contains("`dot`"), "{e}");
}

#[test]
fn a_canvas_is_placed_past_the_maps_tiles_not_the_sprites() {
    let text = format!(
        "{GAME}sprite dot 8x16 (d)\ncanvas pad 64x64\n\
         actor B 8x16 sprite dot {{ }}\n\
         scene S {{\n  spawn B(pos: (8, 16))\n  plot(pad, 0, 0, 1)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lowered(&text, &[sheet(128)]).expect("lowers");
    // No glyphs and no map: the canvas starts at tile 1, whatever the
    // sprites hold.
    assert_eq!(p.canvases[0].first_tile, 1);
    assert_eq!(p.sprites.unwrap().first_tile, 0);
}

#[test]
fn a_stage_of_163_kinds_and_128_sprite_tiles_lowers_as_the_text_helper_does() {
    // The probe through the shared helper too (no art: nothing placed).
    let p = lower_text("g", &source(163)).expect("lowers");
    assert!(p.sprites.is_none());
    assert_eq!(p.maps[0].first_tile, 1);
}
