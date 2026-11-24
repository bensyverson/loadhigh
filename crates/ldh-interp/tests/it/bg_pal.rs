//! Leaf JyB5G2: `bg.pal = NAME` (04 §7 ▸ The background's palette). The
//! background and the fixed layer draw each color index through the
//! palette's BGP byte, which the host hands in from gbcli (`Art::palettes`);
//! objects keep OBP `$E4`. The write lands with its tick's frame, a scene
//! starts at the identity, and an `await fade`'s shift lightens the
//! palette the program set. Reading `bg.pal` is not run, and the checker
//! refuses it (question 992 (a)).

use std::collections::BTreeMap;

use gbcli_protocol::{
    FontAsset, FontGlyph, GlyphOrigin, ImageAsset, ImageKind, ObjectSize, TileEntry,
};
use ldh_interp::{Art, ConvertedImage, Framebuffer, Interp};

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1, font: main }
sprite hero 8x16 (stand)
tiles ts (empty, wall)
font main fixed from \"assets/fonts/main.yaff\"
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
map level cell 8 ram legend { '.': empty, '#': wall, '@': empty spawn Hero } \"\"\"
#.@.
\"\"\"
actor Hero 8x16 sprite hero {
  wait 99
}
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

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// `empty` index 0, `wall` index 3; the hero's top tile index 2, its
/// bottom 1; `H` and `I` inked in their left column; `normal` `$E4` and
/// `inverted` `$1B`, as gbcli answers them.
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
        images: BTreeMap::from([("ts".to_owned(), ts), ("hero".to_owned(), hero)]),
        fonts: BTreeMap::from([("main".to_owned(), main)]),
        palettes: BTreeMap::from([("normal".to_owned(), 0xE4), ("inverted".to_owned(), 0x1B)]),
    }
}

/// `src` after the head, run `ticks` ticks; the interpreter as it stands.
fn after(src: &str, ticks: u32) -> (Framebuffer, Option<u8>) {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    (interp.frame(&art()), interp.bgp(&art()))
}

fn rect(f: &Framebuffer, x: u16, y: u16, w: u16, h: u16) -> Vec<u8> {
    (y..y + h)
        .flat_map(|y| (x..x + w).map(move |x| (x, y)))
        .map(|(x, y)| f.shade(x, y))
        .collect()
}

fn all(f: &Framebuffer, (x, y, w, h): (u16, u16, u16, u16), shade: u8) -> bool {
    rect(f, x, y, w, h).iter().all(|&s| s == shade)
}

/// Tick 0 draws the map and the hud; tick 2 sets `inverted`, tick 5
/// `normal` again.
const FLASH: &str = "scene Level {
  map level
  hud bottom 1
  text \"HI\" at (0, 17)
  wait 2
  bg.pal = inverted
  wait 3
  bg.pal = normal
  wait 99
}
start Level
";

const WALL: (u16, u16, u16, u16) = (0, 0, 8, 8);
const EMPTY: (u16, u16, u16, u16) = (8, 0, 8, 8);
const HERO_TOP: (u16, u16, u16, u16) = (16, 0, 8, 8);
const INK: (u16, u16, u16, u16) = (0, 136, 1, 8);
const PAPER: (u16, u16, u16, u16) = (1, 136, 7, 8);

#[test]
fn a_scene_starts_at_the_identity() {
    let (f, bgp) = after(FLASH, 2);
    assert_eq!(bgp, Some(0xE4));
    assert!(all(&f, WALL, 3) && all(&f, EMPTY, 0));
}

#[test]
fn the_background_and_the_fixed_layer_draw_through_the_palette_set() {
    // Tick 2 sets it, and its frame shows it.
    let (f, bgp) = after(FLASH, 3);
    assert_eq!(bgp, Some(0x1B));
    assert!(all(&f, WALL, 0), "wall, index 3");
    assert!(all(&f, EMPTY, 3), "empty, index 0");
    assert!(
        all(&f, INK, 0),
        "a glyph's ink, index 3, on the fixed layer"
    );
    assert!(all(&f, PAPER, 3), "its paper, index 0");
    // A cell never written is index 0, which the palette shows too.
    assert!(all(&f, (40, 40, 8, 8), 3), "a cell never written");
}

#[test]
fn objects_keep_their_own_palette() {
    let (f, _) = after(FLASH, 3);
    assert!(
        all(&f, HERO_TOP, 2),
        "the hero's top, index 2, under OBP $E4"
    );
}

#[test]
fn setting_it_back_draws_through_it_again() {
    let (f, bgp) = after(FLASH, 6);
    assert_eq!(bgp, Some(0xE4));
    assert!(all(&f, WALL, 3) && all(&f, EMPTY, 0) && all(&f, INK, 3));
}

/// A `goto` cuts a flash short: the next scene starts at the identity,
/// so a palette never leaks into it (04 §7, Revision 35).
#[test]
fn a_goto_does_not_carry_the_palette_into_the_next_scene() {
    let src = "scene A {
  map level
  bg.pal = inverted
  wait 2
  goto B
}
scene B {
  map level
  wait 99
}
start A
";
    assert_eq!(after(src, 1).1, Some(0x1B));
    assert_eq!(after(src, 4).1, Some(0xE4));
}

/// The fade shifts the palette the program set (04 §7 ▸ The background's
/// palette): `$1B`'s shades 3, 2, 1, 0 lightened by 1 are 2, 1, 0, 0,
/// `$06`; the objects' `$E4` by 1 is `$90`.
#[test]
fn a_fade_lightens_the_palette_set() {
    let src = "scene Level {
  map level
  bg.pal = inverted
  wait 1
  await fade out 3
  wait 99
}
start Level
";
    // Tick 1 awaits; tick 2 is the fade's first step, shift ⌊3·1 ÷ 3⌋ = 1.
    let (f, bgp) = after(src, 3);
    assert_eq!(bgp, Some(0x06));
    assert!(
        all(&f, WALL, 0) && all(&f, EMPTY, 2),
        "{:?}",
        rect(&f, 8, 0, 1, 1)
    );
    assert!(all(&f, HERO_TOP, 1), "the hero's index 2 lightened by 1");
}

/// A write inside a `cut` body lands in the window between the armed
/// tick and the resume tick (04 §7 ▸ `cut`; review rv220 F1): the
/// interpreter takes it when the body runs, so the boundary after the
/// armed tick still shows the identity — the register the ROM's own
/// stop there reads — and the landing frame draws through the write,
/// as the ROM's window refresh (its FlushPublished) makes its landing
/// do (crates/ldh-oracle/tests/it/rv220_probes.rs ▸
/// `a_write_inside_a_cut_body_agrees`).
#[test]
fn a_cut_bodys_write_lands_in_the_window() {
    let src = "scene Level {
  map level
  wait 1
  cut { bg.pal = inverted }
  wait 99
}
start Level
";
    // Tick 0 is the scene start; tick 1 arms the cut; the window runs
    // before tick 2's phases.
    let (f, bgp) = after(src, 2);
    assert_eq!(bgp, Some(0xE4), "the boundary after the armed tick");
    assert!(all(&f, WALL, 3) && all(&f, EMPTY, 0));
    let (f, bgp) = after(src, 3);
    assert_eq!(bgp, Some(0x1B), "the landing, the write taken");
    assert!(all(&f, WALL, 0) && all(&f, EMPTY, 3), "the landing frame");
}

/// A host that gave no byte for the palette set has no BGP to report,
/// and the frame draws its background through the identity.
#[test]
fn a_palette_whose_byte_the_host_did_not_give_has_no_bgp() {
    let files = parse_clean("t.ldh", &format!("{HEAD}{FLASH}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap();
    for _ in 0..3 {
        interp.tick(&[]).unwrap();
    }
    let bare = Art {
        palettes: BTreeMap::new(),
        ..art()
    };
    assert_eq!(interp.bgp(&bare), None);
    assert!(all(&interp.frame(&bare), WALL, 3));
}

/// Reading `bg.pal` is not run: at a scene start it holds the identity,
/// which may be no declared palette. The checker refuses every read
/// (D-PALETTE-WRITE-ONLY, rulings ▸ Hundred-twenty-sixth round 1), and
/// its tree holds none, so the stop stays as defense in depth: the read is
/// put into an accepted tree by hand, `p = q` made `p = bg.pal`, and the
/// verdict forced (project/gotchas.md ▸ An executor guard the checker
/// pre-empts). Writing it still runs.
#[test]
fn a_read_of_bg_pal_is_not_run() {
    use ldh_ir::ast::{BuiltinValue, ExprKind, Name, StmtKind, Verdict};
    let refused = "scene Level {\n  wait 1\n  let p: palette = bg.pal\n}\nstart Level\n";
    let files = parse_clean("t.ldh", &format!("{HEAD}{refused}"));
    let codes: Vec<_> = check(&files).diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, [ldh_diag::Code::PaletteWriteOnly]);

    let src = "var p: palette = normal
var q: palette = normal
scene Level {
  bg.pal = inverted
  wait 1
  p = q
  wait 99
}
start Level
";
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let mut checked = check(&files);
    assert!(checked.typed.runnable(), "{:?}", checked.diagnostics);
    let read = checked.typed.scenes[0]
        .script
        .block
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            StmtKind::Assign { value, .. }
                if matches!(value.kind, ExprKind::Name(Name::Global(_))) =>
            {
                Some(value)
            }
            _ => None,
        })
        .expect("p = q");
    read.kind = ExprKind::Name(Name::Builtin(BuiltinValue::BgPal));
    checked.typed.verdict = Verdict::Accepted;
    let mut interp = Interp::new(&checked).unwrap();
    interp.tick(&[]).expect("the write runs");
    let e = interp.tick(&[]).expect_err("the read stops");
    assert!(format!("{e:?}").contains("read"), "{e:?}");
}
