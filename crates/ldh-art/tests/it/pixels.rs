//! Pixel text (`.pixels`), read by gbcli-pixeltext: an image drawn in it
//! converts as the same image drawn in a PNG does, whatever the file is
//! called, as gbcli tells the two apart by content.

use gbcli_protocol::{GbcPalette, NamedPalette, Rgb555};
use ldh_art::{ArtError, PaletteEntry, PaletteIn, convert};

use crate::support::{CLEAR, from_file, one, rgba_png};

const LIGHT: [u8; 4] = [0xAA, 0xAA, 0xAA, 0xFF];
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// A 16x16 sheet text: light and black dots, the rest clear.
const SHEET: &str = "\
format gbcli-pixels 1
size 16 16
color . clear
color l #aaaaaa
color k #000000

rows 0 0
l..............k
................
................
................
................
................
................
................
................
................
................
................
................
................
................
................
";

/// The PNG of `SHEET`.
fn sheet_png() -> Vec<u8> {
    let mut px = vec![CLEAR; 256];
    px[0] = LIGHT;
    px[15] = BLACK;
    rgba_png(16, 16, &px)
}

/// The light dot is shade 1 in the first object, the black dot shade 3 in
/// the second (low plane, then high plane, of each one's first row).
fn assert_drawn(art: &ldh_interp::Art) {
    let data = &art.images["s"].data;
    assert_eq!(&data[..2], [0x80, 0x00]);
    assert_eq!(&data[32..34], [0x01, 0x01]);
}

fn request(file: &str, bytes: &[u8]) -> ldh_art::Request {
    from_file(one("sprites/s.16x16.png", sheet_png()), file, bytes)
}

#[test]
fn a_sheet_in_pixel_text_converts_as_the_same_sheet_in_a_png() {
    let text = convert(&request("assets/sprites/s.pixels", SHEET.as_bytes())).unwrap();
    let png = convert(&request("assets/sprites/s.png", &sheet_png())).unwrap();
    assert_eq!(text.images["s"].asset, png.images["s"].asset);
    assert_eq!(text.images["s"].data, png.images["s"].data);
    assert_eq!(text.shades, png.shades);
    // And it drew something: the light dot is shade 1, the black shade 3.
    assert_drawn(&text);
}

#[test]
fn pixel_text_is_told_by_content_whatever_the_file_is_named() {
    let art = convert(&request("assets/sprites/s.png", SHEET.as_bytes())).unwrap();
    assert_drawn(&art);
}

#[test]
fn a_byte_order_mark_before_pixel_text_is_skipped() {
    let mut bom = "\u{FEFF}".as_bytes().to_vec();
    bom.extend(SHEET.as_bytes());
    let art = convert(&request("assets/sprites/s.pixels", &bom)).unwrap();
    assert_drawn(&art);
}

#[test]
fn a_png_in_a_file_named_pixels_is_still_a_png() {
    let art = convert(&request("assets/sprites/s.pixels", &sheet_png())).unwrap();
    assert_drawn(&art);
}

#[test]
fn a_file_named_pixels_that_does_not_parse_is_refused_by_name() {
    let e = convert(&request("assets/sprites/s.pixels", b"not pixel text")).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/sprites/s.pixels");
    // A parse error says where.
    let broken = SHEET.replace("rows 0 0", "rows 0 0\nxx");
    let e = convert(&request("assets/sprites/s.pixels", broken.as_bytes())).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
}

#[test]
fn a_palette_entry_resolves_through_the_requests_palettes() {
    // `p 1` is the light gray the palette `p` holds at entry 1; `p 3` black.
    let text = SHEET
        .replace("color l #aaaaaa", "color l p 1")
        .replace("color k #000000", "color k p 3");
    let gray = |g: u8| Rgb555::from_rgb888(g, g, g);
    let mut req = request("assets/sprites/s.pixels", text.as_bytes());
    req.palettes.push(PaletteIn {
        name: "p".into(),
        wire: NamedPalette {
            name: "p".into(),
            colors: GbcPalette([gray(0xFF), gray(0xAA), gray(0x55), gray(0)]),
        },
        entries: [
            PaletteEntry::Gray(0),
            PaletteEntry::Gray(1),
            PaletteEntry::Gray(2),
            PaletteEntry::Gray(3),
        ],
    });
    let art = convert(&req).unwrap();
    assert_drawn(&art);
}

#[test]
fn a_palette_entry_with_no_such_palette_is_refused_by_name() {
    let text = SHEET.replace("color l #aaaaaa", "color l p 1");
    let e = convert(&request("assets/sprites/s.pixels", text.as_bytes())).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/sprites/s.pixels");
}

#[test]
fn a_dmg_entry_is_refused_since_the_plan_declares_no_dmg_line() {
    let text = SHEET.replace("color l #aaaaaa", "color l dmg 1");
    let e = convert(&request("assets/sprites/s.pixels", text.as_bytes())).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
}

#[test]
fn a_tileset_in_pixel_text_converts_as_the_same_tileset_in_a_png() {
    let text = "format gbcli-pixels 1\nsize 8 8\ncolor l #aaaaaa\ncolor k #000000\n\nrows 0 0\n\
                llllkkkk\nllllkkkk\nllllkkkk\nllllkkkk\nllllkkkk\nllllkkkk\nllllkkkk\nllllkkkk\n";
    let px: Vec<[u8; 4]> = (0..64)
        .map(|i| if i % 8 < 4 { LIGHT } else { BLACK })
        .collect();
    let png = rgba_png(8, 8, &px);
    let from_text = convert(&from_file(
        one("tiles/t.png", png.clone()),
        "assets/tiles/t.pixels",
        text.as_bytes(),
    ))
    .unwrap();
    let from_png = convert(&one("tiles/t.png", png)).unwrap();
    assert_eq!(from_text.images["t"].asset, from_png.images["t"].asset);
    assert_eq!(from_text.images["t"].data, from_png.images["t"].data);
}
