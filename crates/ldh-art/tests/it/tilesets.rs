//! Tilesets and backgrounds: unique 8x8 tiles in order of first use, and
//! one map entry a tile (gbcli's `bg::check`).

use gbcli_protocol::{Flip, ImageKind, TileEntry};
use ldh_art::{ArtError, convert};

use crate::support::{BLACK, WHITE, one, rgba_png};

/// A `cols` x `rows` image of tiles, each solid white or black as `which`
/// says by `(col, row)`.
fn solid(cols: u32, rows: u32, which: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    let mut px = Vec::new();
    for y in 0..rows * 8 {
        for x in 0..cols * 8 {
            px.push(if which(x / 8, y / 8) { BLACK } else { WHITE });
        }
    }
    rgba_png(cols * 8, rows * 8, &px)
}

fn entry(index: u32) -> Option<TileEntry> {
    Some(TileEntry {
        index,
        flip: Flip::None,
        palette: None,
    })
}

#[test]
fn a_tileset_keeps_each_unique_tile_once_in_order_of_first_use() {
    // White, black, white: two unique tiles, three cells.
    let art = convert(&one("tiles/t.png", solid(3, 1, |c, _| c == 1))).unwrap();
    let t = &art.images["t"];
    assert_eq!(t.asset.kind, ImageKind::Tiles);
    assert_eq!((t.asset.width, t.asset.height, t.asset.tiles), (3, 1, 2));
    assert_eq!(t.asset.tile_map, [entry(0), entry(1), entry(0)]);
    assert_eq!(t.data, [vec![0u8; 16], vec![0xFFu8; 16]].concat());
    assert_eq!(t.asset.frames, None);
    assert_eq!(t.asset.obp, None);
    assert_eq!(t.asset.object_size, None);
}

#[test]
fn a_background_is_a_tileset_whose_map_is_the_image() {
    // Black, white / white, black: tiles [black, white], map 0 1 / 1 0.
    let art = convert(&one("bg/p.png", solid(2, 2, |c, r| c == r))).unwrap();
    let p = &art.images["p"];
    assert_eq!(p.asset.kind, ImageKind::Bg);
    assert_eq!(p.asset.tiles, 2);
    assert_eq!(p.asset.tile_map, [entry(0), entry(1), entry(1), entry(0)]);
    assert_eq!(p.data, [vec![0xFFu8; 16], vec![0u8; 16]].concat());
}

#[test]
fn the_label_is_gbclis_for_the_stem() {
    let mut r = one("tiles/level_tiles.png", solid(1, 1, |_, _| false));
    r.images[0].name = "world".to_owned();
    let art = convert(&r).unwrap();
    assert_eq!(art.images["world"].asset.label, "LevelTiles");
    assert_eq!(art.images["world"].asset.source, "tiles/level_tiles.png");
}

#[test]
fn a_size_that_is_no_whole_tiles_is_refused_naming_the_file() {
    let px = vec![WHITE; 9 * 8];
    let e = convert(&one("tiles/t.png", rgba_png(9, 8, &px))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/tiles/t.png"), "{e}");
    assert!(e.to_string().contains("multiples of 8"), "{e}");
}

#[test]
fn a_transparent_pixel_in_a_background_is_refused() {
    let mut px = vec![WHITE; 64];
    px[3] = [0, 0, 0, 0];
    let e = convert(&one("bg/p.png", rgba_png(8, 8, &px))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("transparen"), "{e}");
}

#[test]
fn more_than_256_unique_tiles_are_refused() {
    // 32 x 9 tiles, each its own pattern: 288 unique.
    let mut px = Vec::new();
    for y in 0..9 * 8u32 {
        for x in 0..32 * 8u32 {
            let tile = (y / 8) * 32 + x / 8;
            let bit = (y % 8) * 8 + x % 8;
            // A 9-bit tile number spread over the tile's first 9 pixels.
            px.push(if bit < 9 && (tile >> bit) & 1 == 1 {
                BLACK
            } else {
                WHITE
            });
        }
    }
    let e = convert(&one("tiles/t.png", rgba_png(256, 72, &px))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("288"), "{e}");
}

#[test]
fn an_image_outside_the_three_directories_is_refused_by_name() {
    let e = convert(&one("music/t.png", solid(1, 1, |_, _| false))).unwrap_err();
    assert!(matches!(e, ArtError::Unsupported { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/music/t.png"), "{e}");
}
