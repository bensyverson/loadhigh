//! A `show` band's blank line is the palette's color index 0 (04 §7 ▸ The
//! `show` target, Revision 1790; question 79 as Ben ruled it 2026-11-23):
//! on the DMG a disabled background draws index 0 through BGP, so a blank
//! line is white only while the palette maps index 0 to white. A cut's
//! blank frames stay white, the LCD being off.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
use ldh_interp::{Art, ConvertedImage, Framebuffer, Interp};

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1 }
tiles ts (empty, wall)
palette inverted (black, darkgray, lightgray, white)
map level cell 8 ram legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
raster veil show {
  lines 0..4: false
}
";

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// `empty` is index 0 and `wall` index 3; `inverted` is `$1B`, as gbcli
/// answers it.
fn art() -> Art {
    let entry = |index| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    let ts = ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Tiles,
            source: "assets/tiles/ts.png".to_owned(),
            label: "ts".to_owned(),
            width: 2,
            height: 1,
            tiles: 2,
            frames: None,
            objects: None,
            object_size: None,
            obp: None,
            preview: String::new(),
            tile_map: vec![entry(0), entry(1)],
            gbc: None,
        },
        data: [solid(0), solid(3)].concat(),
    };
    Art {
        shades: Vec::new(),
        images: BTreeMap::from([("ts".to_owned(), ts)]),
        fonts: BTreeMap::new(),
        palettes: BTreeMap::from([("inverted".to_owned(), 0x1B)]),
    }
}

fn after(scene: &str, ticks: u32) -> Framebuffer {
    let files = parse_clean("t.ldh", &format!("{HEAD}{scene}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    interp.frame(&art())
}

fn row(f: &Framebuffer, y: u16, x: std::ops::Range<u16>) -> Vec<u8> {
    x.map(|x| f.shade(x, y)).collect()
}

const IDENTITY: &str = "scene Level {
  map level
  raster veil
  wait 99
}
start Level
";

const INVERTED: &str = "scene Level {
  map level
  raster veil
  bg.pal = inverted
  wait 99
}
start Level
";

#[test]
fn a_blank_line_is_white_under_the_identity_palette() {
    let f = after(IDENTITY, 2);
    // Blank: index 0 is white, though the wall's tile is under it.
    assert_eq!(row(&f, 2, 0..8), [0; 8]);
    // Shown: the wall's index 3 is black.
    assert_eq!(row(&f, 5, 0..8), [3; 8]);
}

#[test]
fn a_blank_line_is_the_palettes_index_0_not_white() {
    let f = after(INVERTED, 2);
    // Blank: index 0 through BGP $1B is black, over the wall and the
    // empty cell alike.
    assert_eq!(row(&f, 2, 0..16), [3; 16]);
    // Shown: the wall (index 3) is white, the empty cell (index 0) black.
    assert_eq!(row(&f, 5, 0..16), [[0; 8], [3; 8]].concat());
}
