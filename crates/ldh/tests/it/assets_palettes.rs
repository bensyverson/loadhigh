//! Leaf JyB5G2: each declared palette goes to gbcli as one of its own
//! `NamedPalettes` (09 ▸ Palettes), the grays as gbcli's known gray
//! palette, `#ffffff #aaaaaa #555555 #000000`. Since the shade table
//! (question 993) ldh-assets builds each palette's BGP byte itself from
//! gbcli's per-color answer (`ImagesMade.color_shades`, protocol 10): a
//! gray entry is its shade whatever the rule, and a hex entry its
//! color's, so `ldh` holds no copy of the rule (04 §7 ▸ The background's
//! palette). Each `shade` item's pin goes with them, ahead of every
//! automatic rule.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{ColorShade, GbcPalette, NamedPalette, Rgb555, ShadePin, ShadeSource};

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

const FLASH: &str = "game Flash { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
palette red (white, #fca, #a54b0c, #000)
scene S {
  wait 1
}
start S
";

fn gray(v: u8) -> Rgb555 {
    Rgb555::from_rgb888(v, v, v)
}

#[test]
fn each_palette_goes_to_gbcli_with_its_colors() {
    let p = plan_of(FLASH, "game");
    let (w, l, d, b) = (gray(0xff), gray(0xaa), gray(0x55), gray(0));
    assert_eq!(
        p.manifest.palettes.palettes,
        vec![
            NamedPalette {
                name: "normal".into(),
                colors: GbcPalette([w, l, d, b]),
            },
            NamedPalette {
                name: "inverted".into(),
                colors: GbcPalette([b, d, l, w]),
            },
            NamedPalette {
                name: "red".into(),
                colors: GbcPalette([
                    w,
                    Rgb555::from_rgb888(0xff, 0xcc, 0xaa),
                    Rgb555::from_rgb888(0xa5, 0x4b, 0x0c),
                    b
                ]),
            },
        ]
    );
    assert_eq!(
        p.manifest.palettes.dmg, None,
        "the art's shade rule stays gbcli's"
    );
    assert!(p.manifest.images.is_empty());
    assert!(!p.is_empty(), "palettes alone are something to convert");
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assets-palettes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The pixel text of a background in `#ffffff` and `#c0c0c0` alone, two
/// colors no known palette holds (question 993; the shade table ▸ the
/// correction to What today does): gbcli's stretched rule runs white to
/// `#c0c0c0`, so every gray but white lies past the dark end.
fn stretched_pixels() -> String {
    let rows: String = (0..8).map(|_| "11222222\n").collect();
    format!("format gbcli-pixels 1\nsize 8 8\ncolor 1 #ffffff\ncolor 2 #c0c0c0\nrows 0 0\n{rows}")
}

/// A palette's grays are its shades under any rule, not gbcli's answer
/// for the gray's color: with the art above stretching white to
/// `#c0c0c0`, `lightgray`'s `#aaaaaa`, no art color, lies past the dark
/// end, so `normal` is `$E4` and `inverted` `$1B` whatever the rule
/// decided (the shade table ▸ 3: palette grays are shades, an art color
/// is a color). Red today: the byte is gbcli's answer, and the stretched
/// rule maps the grays past the dark end to shade 3.
#[test]
fn palette_grays_are_shades_under_the_stretched_rule() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("stretched");
    fs::write(dir.join("pic.pixels"), stretched_pixels()).unwrap();
    let src = "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, dir.to_str().unwrap());
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts");
    assert_eq!(art.palettes.get("normal"), Some(&0xE4));
    assert_eq!(art.palettes.get("inverted"), Some(&0x1B));
}

/// Each `shade` item goes to gbcli as one of its own `pins` (the shade
/// table ▸ 1), the color truncated to RGB555 — `#f80` doubles to
/// `#ff8800` and keeps each channel's top 5 bits, gbcli's identity rule
/// for a color — and the shade the gray names, white 0 to black 3.
#[test]
fn each_pin_goes_to_gbcli_truncated_to_rgb555() {
    let src = "game G { target: dmg, edition: 1 }
shade #346856 darkgray
shade #f80 lightgray
palette normal (white, lightgray, darkgray, black)
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    assert_eq!(
        p.manifest.palettes.pins,
        vec![
            ShadePin {
                color: Rgb555::from_rgb888(0x34, 0x68, 0x56),
                shade: 2,
            },
            ShadePin {
                color: Rgb555::from_rgb888(0xff, 0x88, 0x00),
                shade: 1,
            },
        ]
    );
    // The art's shade rule stays gbcli's: no `dmg` line is sent.
    assert_eq!(p.manifest.palettes.dmg, None);
}

/// A pin overrides its own color in a palette's byte, and moves no other
/// color: with art stretching white to `#c0c0c0`, the pin
/// `shade #c0c0c0 lightgray` makes the pinned entry's shade 1 while the
/// unpinned `#e0e0e0` keeps the stretch's answer, where without the pin
/// the stretch, the art's darkest color, gives `#c0c0c0` shade 3 (the
/// shade table ▸ 2). Red today: the pins are not sent. (The palette held
/// `#c0c0c0` twice until W-PALETTE-COLORS-MERGE made a repeat a
/// warning, review rv220 F3; the unpinned `#e0e0e0` serves the "moves no
/// other color" half the repeat never could.)
#[test]
fn a_pin_overrides_its_own_color_in_the_palettes_byte() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let art_of = |dir: &str, src: &str| {
        let dir = scratch(dir);
        fs::write(dir.join("pic.pixels"), stretched_pixels()).unwrap();
        let p = plan_of(src, dir.to_str().unwrap());
        ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts")
    };
    let stretched = "game G { target: dmg, edition: 1 }
palette hexed (white, #c0c0c0, #e0e0e0, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let pinned = "game G { target: dmg, edition: 1 }
shade #c0c0c0 lightgray
palette hexed (white, #c0c0c0, #e0e0e0, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let plain = art_of("pin-none", stretched);
    // The stretch: #c0c0c0, the art's darkest, is shade 3; #e0e0e0,
    // between white and it, is shade 1.
    assert_eq!(plain.palettes.get("hexed"), Some(&0xDC));
    let art = art_of("pin-one", pinned);
    // Only the pinned color's entry moved, 3 to 1; #e0e0e0 keeps the
    // stretch's answer 1, white stays 0 and black 3, a palette gray being
    // its shade whatever the rule.
    assert_eq!(art.palettes.get("hexed"), Some(&0xD4));
    // And gbcli's answer marks the pinned color as pinned, so the build's
    // listing leaves it out.
    let pin = Rgb555::from_rgb888(0xc0, 0xc0, 0xc0);
    let ruled = |shades: &[ColorShade]| {
        shades
            .iter()
            .find(|s| s.color == pin)
            .map(|s| (s.shade, s.rule))
    };
    assert_eq!(
        ruled(&plain.shades),
        Some((3, ShadeSource::Stretched)),
        "{:?}",
        plain.shades
    );
    assert_eq!(
        ruled(&art.shades),
        Some((1, ShadeSource::Pinned)),
        "{:?}",
        art.shades
    );
}

/// gbcli answers each palette's byte, with no image to convert: the
/// identity is `$E4`, the flash's inverse `$1B` (09 ▸ Palettes).
#[test]
fn gbcli_answers_each_palettes_bgp_byte() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("bytes");
    let p = plan_of(FLASH, dir.to_str().unwrap());
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts");
    assert_eq!(art.palettes.get("normal"), Some(&0xE4));
    assert_eq!(art.palettes.get("inverted"), Some(&0x1B));
    // #fca is lighter than lightgray, #a54b0c darker than darkgray: gbcli's
    // plain nearest shade, with no art to stretch over.
    assert!(art.palettes.contains_key("red"), "{:?}", art.palettes);
    assert!(art.images.is_empty());
}

/// `palette Bg` warns (W-PALETTE-NAME-BUILTIN) and compiles, and gbcli
/// refuses its name at deserialization, so it is not sent under that name
/// (09 Revision 1254): one refused name would stop the whole conversion.
/// Its colors go under a stand-in of ldh-assets' own, so gbcli's shade
/// answer covers them, and the plan keeps the declaration's name for the
/// byte it builds.
const BG: &str = "game G { target: dmg, edition: 1 }
palette Bg (white, lightgray, darkgray, black)
scene S {
  bg.pal = Bg
  wait 1
}
start S
";

const BG_HEX: &str = "game G { target: dmg, edition: 1 }
palette Bg (white, #fca, darkgray, black)
scene S {
  bg.pal = Bg
  wait 1
}
start S
";

fn plan_warned(src: &str) -> ldh_assets::Plan {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity == ldh_diag::Severity::Warning),
        "{:?}",
        checked.diagnostics
    );
    assert!(
        checked
            .diagnostics
            .iter()
            .any(|d| d.code == ldh_diag::Code::PaletteNameBuiltin),
        "the name is warned of: {:?}",
        checked.diagnostics
    );
    ldh_assets::plan(checked.runnable().expect("accepted"), Path::new("game"))
}

#[test]
fn a_palette_name_gbcli_refuses_is_not_sent_under_its_name() {
    let p = plan_warned(BG);
    assert_eq!(p.manifest.palettes.palettes.len(), 1);
    assert_eq!(
        p.manifest.palettes.palettes[0].name, "palette",
        "the first free stand-in, never Bg"
    );
    assert_eq!(p.palettes.len(), 1, "the colors stay in the plan");
    assert_eq!(p.palettes[0].name, "Bg");
    assert!(!p.is_empty(), "the colors are something to convert");
}

/// The DMG target still builds the palette's byte: a gray entry is its
/// shade, which no gbcli answer is needed for.
#[test]
fn a_palette_name_gbcli_refuses_still_builds_its_byte() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("refused-name");
    let p = plan_warned(BG);
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts");
    assert_eq!(art.palettes.get("Bg"), Some(&0xE4), "{:?}", art.palettes);
}

/// A hex entry needs gbcli's shade answer, which the stand-in name brings:
/// refused under `Bg`, the palette's colors still get one, so the byte
/// builds where sending none of the palette would leave it unanswered.
#[test]
fn a_palette_name_gbcli_refuses_with_a_hex_entry_still_builds() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("refused-name-hex");
    let p = plan_warned(BG_HEX);
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts");
    let byte = *art.palettes.get("Bg").expect("the palette's byte");
    assert_eq!(byte & 0b11, 0, "white is shade 0: {byte:#04x}");
    assert_eq!(byte >> 4 & 0b11, 2, "darkgray is shade 2: {byte:#04x}");
    assert_eq!(byte >> 6 & 0b11, 3, "black is shade 3: {byte:#04x}");
}
