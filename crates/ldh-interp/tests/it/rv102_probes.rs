//! Review rv102's probes of the framebuffer (`Interp::frame`), red where
//! the frame differs from what the cartridge would show.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Framebuffer, Interp};

use crate::support::{check, parse_clean};

fn entry(index: u32) -> Option<TileEntry> {
    Some(TileEntry {
        index,
        flip: Default::default(),
        palette: None,
    })
}

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// A one-frame 8x16 sheet `hero` whose every pixel is index 2.
fn art() -> Art {
    let hero = ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: "assets/sprites/hero.png".to_owned(),
            label: "hero".to_owned(),
            width: 1,
            height: 2,
            tiles: 2,
            frames: Some(1),
            objects: Some(1),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: vec![entry(0)],
            gbc: None,
        },
        data: [solid(2), solid(2)].concat(),
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("hero".to_owned(), hero)]),
        fonts: BTreeMap::new(),
    }
}

pub(crate) fn frame_after(src: &str, ticks: u32) -> Framebuffer {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    interp.frame(&art())
}

/// A top HUD's rows show no objects on the cartridge: the split's STAT
/// entry turns OBJ on only at the line below the HUD, "sprites are
/// disabled above the split so they don't draw over the HUD" (05 ▸ HUD
/// line 92; 06 ▸ Window and sprites at a split, line 114). The frame
/// draws the hero over the HUD's row.
#[test]
fn rv102_a_top_hud_row_shows_no_objects() {
    let src = "game G { target: dmg, edition: 1 }
sprite hero 8x16 (stand)
tiles ts (empty, wall)
map level cell 8 ram legend { '.': empty, '@': empty spawn Hero } \"\"\"
..@.
\"\"\"
actor Hero 8x16 sprite hero {
  wait 99
}
scene S {
  map level
  hud top 1
  wait 99
}
start S
";
    let f = frame_after(src, 2);
    // The hero stands at (16, 0) to (23, 15): rows 0 to 7 are the HUD's.
    assert_eq!(f.shade(16, 8), 2, "below the HUD the hero shows");
    assert_eq!(
        f.shade(16, 0),
        0,
        "on the HUD's row the cartridge has OBJ off: no hero"
    );
}
