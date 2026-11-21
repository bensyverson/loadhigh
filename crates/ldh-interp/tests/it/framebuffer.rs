//! Phase 6's view as pixels (07 ▸ Portability: the interpreter hands out a
//! framebuffer, a host renders it): [`Interp::frame`] draws the screen the
//! tick left from the art a host converted through gbcli, handed in as
//! gbcli's own types and the bytes its conversion kept. Its size and its
//! object limits are the target profile's (criterion tGz).

use std::collections::BTreeMap;

use gbcli_protocol::{
    FontAsset, FontGlyph, GlyphOrigin, ImageAsset, ImageKind, ObjectSize, TileEntry,
};
use ldh_interp::{Art, ConvertedImage, Framebuffer, Interp};
use ldh_target::Target;

use crate::support::{check, parse_clean};

/// A tileset of two kinds, `empty` and `wall`; a sprite of one 8x16
/// frame; a fixed font; and a map that spawns a `Hero` on its row.
const GAME: &str = "game G { target: dmg, edition: 1, font: main }
sprite hero 8x16 (stand)
tiles ts (empty, wall)
font main fixed from \"assets/fonts/main.yaff\"
";

fn entry(index: u32) -> Option<TileEntry> {
    Some(TileEntry {
        index,
        flip: Default::default(),
        palette: None,
    })
}

fn image(
    kind: ImageKind,
    label: &str,
    size: (u32, u32),
    map: Vec<Option<TileEntry>>,
) -> ImageAsset {
    let sheet = kind == ImageKind::Sprites;
    ImageAsset {
        kind,
        source: format!("assets/{}/{label}.png", kind.dir()),
        label: label.to_owned(),
        width: size.0,
        height: size.1,
        tiles: map.iter().flatten().count() as u32 * if sheet { 2 } else { 1 },
        frames: sheet.then_some(size.0),
        objects: sheet.then_some(1),
        object_size: sheet.then_some(ObjectSize::Tall),
        obp: None,
        preview: String::new(),
        tile_map: map,
        gbc: None,
    }
}

/// One 8x8 tile of 2bpp whose every pixel is color index `c`.
fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// `ts`: `empty` is index 0, `wall` index 3. `hero`: its top tile index
/// 2, its bottom index 1. `main`: `H` and `I` with ink in their left
/// column only.
fn art() -> Art {
    let ts = ConvertedImage {
        asset: image(ImageKind::Tiles, "ts", (2, 1), vec![entry(0), entry(1)]),
        data: [solid(0), solid(3)].concat(),
    };
    let hero = ConvertedImage {
        asset: image(ImageKind::Sprites, "hero", (1, 2), vec![entry(0)]),
        data: [solid(2), solid(1)].concat(),
    };
    let glyph = |key: &str| FontGlyph {
        key: key.to_owned(),
        width: 8,
        rows: [0x80; 8],
        origin: GlyphOrigin::Drawn,
    };
    let main = FontAsset {
        source: "assets/fonts/main.yaff".to_owned(),
        label: "Main".to_owned(),
        fixed: true,
        glyphs: vec![glyph("H"), glyph("I")],
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("ts".to_owned(), ts), ("hero".to_owned(), hero)]),
        fonts: BTreeMap::from([("main".to_owned(), main)]),
    }
}

/// The frame after `ticks` ticks of `src` after the game's head.
fn frame_after(src: &str, ticks: u32) -> Framebuffer {
    let files = parse_clean("t.ldh", &format!("{GAME}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    interp.frame(&art())
}

/// Every pixel of the rectangle from (`x`, `y`), `w` by `h`.
fn rect(f: &Framebuffer, x: u16, y: u16, w: u16, h: u16) -> Vec<u8> {
    (y..y + h)
        .flat_map(|y| (x..x + w).map(move |x| (x, y)))
        .map(|(x, y)| f.shade(x, y))
        .collect()
}

const LEVEL: &str =
    "map level cell 8 ram legend { '.': empty, '#': wall, '@': empty spawn Hero } \"\"\"
#.@.
\"\"\"
actor Hero 8x16 sprite hero {
  wait 99
}
scene Level {
  map level
  hud bottom 1
  text \"HI\" at (0, 17)
  wait 99
}
start Level
";

#[test]
fn the_frame_is_the_profiles_screen() {
    let f = frame_after(LEVEL, 2);
    let s = Target::Dmg.profile().screen;
    assert_eq!((f.width, f.height), (s.width_px(), s.height_px()));
    assert_eq!(
        f.shades.len(),
        usize::from(s.width_px()) * usize::from(s.height_px())
    );
}

#[test]
fn the_map_draws_its_kinds_tiles_and_a_cell_never_written_is_shade_0() {
    let f = frame_after(LEVEL, 2);
    assert!(rect(&f, 0, 0, 8, 8).iter().all(|&s| s == 3), "wall");
    assert!(rect(&f, 8, 0, 8, 8).iter().all(|&s| s == 0), "empty");
    // The hero's bottom half stands below the map at x 16 to 23.
    assert!(
        rect(&f, 0, 8, 16, 8).iter().all(|&s| s == 0),
        "below the map"
    );
    assert!(
        rect(&f, 24, 8, 136, 128).iter().all(|&s| s == 0),
        "below the map"
    );
}

#[test]
fn an_actor_draws_its_frame_at_its_position() {
    let f = frame_after(LEVEL, 2);
    // `@` is cell (2, 0): the hero's top tile over its bottom one.
    assert!(rect(&f, 16, 0, 8, 8).iter().all(|&s| s == 2), "top");
    assert!(rect(&f, 16, 8, 8, 8).iter().all(|&s| s == 1), "bottom");
    assert!(rect(&f, 24, 0, 8, 16).iter().all(|&s| s == 0), "beside it");
}

#[test]
fn a_hud_shows_its_text_in_the_font() {
    let f = frame_after(LEVEL, 2);
    // `H` and `I` from cell (0, 17): ink in each glyph's left column.
    for x in 0..16u16 {
        let want = if x % 8 == 0 { 3 } else { 0 };
        assert!(
            rect(&f, x, 136, 1, 8).iter().all(|&s| s == want),
            "column {x}"
        );
    }
}

#[test]
fn a_frame_before_the_text_lands_does_not_show_it() {
    // Tick 0's writes are applied with the display off at the scene
    // start's cut, so they show after the first tick only.
    let f = frame_after(LEVEL, 0);
    assert!(rect(&f, 0, 136, 16, 8).iter().all(|&s| s == 0));
}

/// Eleven heroes on one row: the line shows the profile's 10, the first
/// in the table; the eleventh is not drawn.
#[test]
fn a_line_shows_the_profiles_per_line_limit_of_objects() {
    let src = "map level cell 8 ram legend { '.': empty, '@': empty spawn Hero in heroes } \"\"\"
@@@@@@@@@@@.
\"\"\"
actor Hero 8x16 sprite hero {
  wait 99
}
pool heroes: Hero[11]
scene Level {
  map level
  wait 99
}
start Level
";
    let f = frame_after(src, 2);
    let per_line = Target::Dmg.profile().oam.per_line;
    let drawn: Vec<bool> = (0..11u16).map(|k| f.shade(k * 8, 0) == 2).collect();
    assert_eq!(drawn.iter().filter(|&&d| d).count(), usize::from(per_line));
    assert!(!drawn[10], "the eleventh in the table is the one dropped");
}

/// A band's `scroll.x` moves its lines and leaves the others at the
/// camera's.
#[test]
fn a_band_scrolls_its_lines() {
    let src = "raster nudge scroll.x {
  lines 0..4: 8
}
map level cell 8 ram legend { '.': empty, '#': wall } \"\"\"
#.#.
\"\"\"
scene Level {
  map level
  raster nudge
  wait 99
}
start Level
";
    let f = frame_after(src, 2);
    assert_eq!(f.shade(0, 0), 0, "line 0 starts at x 8, `.`");
    assert_eq!(f.shade(8, 0), 3, "then `#`");
    assert_eq!(f.shade(0, 4), 3, "line 4 is the camera's");
}
