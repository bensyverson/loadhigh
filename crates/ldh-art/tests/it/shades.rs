//! The project's shade rule (gbcli's, crates/build/src/images/shades.rs):
//! known grays map exactly, other art stretches over the range it uses,
//! pins win, and a palette's byte is built from the same answer.

use gbcli_protocol::{GbcPalette, NamedPalette, Rgb555, ShadePin, ShadeSource};
use ldh_art::{ArtError, PaletteEntry, PaletteIn, convert};

use crate::support::{one, png, rgba_png};

/// An 8x8 tileset whose first row is `a` x4 then `b` x4, the rest `rest`.
fn strip(a: [u8; 4], b: [u8; 4], rest: [u8; 4]) -> Vec<u8> {
    let mut px = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            px.push(match (y, x) {
                (0, 0..=3) => a,
                (0, _) => b,
                _ => rest,
            });
        }
    }
    rgba_png(8, 8, &px)
}

fn palette(name: &str, entries: [PaletteEntry; 4]) -> PaletteIn {
    let colors = entries.map(|e| match e {
        PaletteEntry::Gray(s) => [0xFF, 0xAA, 0x55, 0x00][usize::from(s)],
        PaletteEntry::Rgb([r, ..]) => r,
    });
    PaletteIn {
        name: name.to_owned(),
        wire: NamedPalette {
            name: name.to_owned(),
            colors: GbcPalette(colors.map(|g| Rgb555::from_rgb888(g, g, g))),
        },
        entries,
    }
}

#[test]
fn the_four_grays_are_known_and_map_exactly() {
    // Row 0: white x4, light x4; row 1: dark x4, black x4; the rest white.
    let mut px = vec![[255, 255, 255, 255]; 64];
    px[4..8].fill([170, 170, 170, 255]);
    for x in 0..4 {
        px[8 + x] = [85, 85, 85, 255];
    }
    for x in 4..8 {
        px[8 + x] = [0, 0, 0, 255];
    }
    let art = convert(&one("tiles/t.png", rgba_png(8, 8, &px))).unwrap();
    let data = &art.images["t"].data;
    assert_eq!(data.len(), 16);
    // Shades 0 0 0 0 1 1 1 1, then 2 2 2 2 3 3 3 3, then white.
    assert_eq!(&data[..4], [0x0F, 0x00, 0x0F, 0xFF]);
    assert!(data[4..].iter().all(|&b| b == 0));
    let kinds: Vec<_> = art.shades.iter().map(|s| (s.shade, s.rule)).collect();
    assert_eq!(kinds.len(), 4);
    assert!(kinds.iter().all(|&(_, rule)| rule == ShadeSource::Known));
}

#[test]
fn other_colors_stretch_over_the_range_the_art_uses() {
    // #c0c0c0 is the lightest color in the project: shade 0. #404040, the
    // darkest, is shade 3.
    let r = one(
        "tiles/t.png",
        strip(
            [0xC0, 0xC0, 0xC0, 255],
            [0x40, 0x40, 0x40, 255],
            [0xC0, 0xC0, 0xC0, 255],
        ),
    );
    let art = convert(&r).unwrap();
    let data = &art.images["t"].data;
    // Row 0: shade 0 x4, shade 3 x4.
    assert_eq!(&data[..2], [0x0F, 0x0F]);
    assert!(
        art.shades
            .iter()
            .all(|s| s.rule == ShadeSource::Stretched && s.art)
    );
}

#[test]
fn a_mid_gray_takes_the_nearest_shade_of_the_stretch() {
    // White, #808080 and black are no known palette: lightness stretches
    // over 0 to 255, and #808080 is nearer shade 1 than 2.
    let r = one(
        "tiles/t.png",
        strip([255; 4], [0x80, 0x80, 0x80, 255], [0, 0, 0, 255]),
    );
    let art = convert(&r).unwrap();
    let data = &art.images["t"].data;
    // Row 0: shade 0 x4, shade 1 x4.
    assert_eq!(&data[..2], [0x0F, 0x00]);
    // The rest is black, shade 3.
    assert_eq!(&data[2..4], [0xFF, 0xFF]);
}

#[test]
fn a_pin_moves_its_own_color_only() {
    let mut r = one(
        "tiles/t.png",
        strip(
            [0xC0, 0xC0, 0xC0, 255],
            [0x40, 0x40, 0x40, 255],
            [0x40, 0x40, 0x40, 255],
        ),
    );
    r.pins.push(ShadePin {
        color: Rgb555::from_rgb888(0xC0, 0xC0, 0xC0),
        shade: 2,
    });
    let art = convert(&r).unwrap();
    // Row 0: shade 2 x4, shade 3 x4.
    assert_eq!(&art.images["t"].data[..2], [0x0F, 0xFF]);
    let pinned: Vec<_> = art
        .shades
        .iter()
        .filter(|s| s.rule == ShadeSource::Pinned)
        .collect();
    assert_eq!(pinned.len(), 1);
}

#[test]
fn a_palettes_grays_are_its_shades_whatever_the_rule() {
    let mut r = one(
        "tiles/t.png",
        strip(
            [0xC0, 0xC0, 0xC0, 255],
            [0x40, 0x40, 0x40, 255],
            [0x40, 0x40, 0x40, 255],
        ),
    );
    r.palettes = vec![
        palette("normal", [0, 1, 2, 3].map(PaletteEntry::Gray)),
        palette("inverted", [3, 2, 1, 0].map(PaletteEntry::Gray)),
    ];
    let art = convert(&r).unwrap();
    assert_eq!(art.palettes["normal"], 0xE4);
    assert_eq!(art.palettes["inverted"], 0x1B);
}

#[test]
fn a_palettes_color_entry_takes_its_colors_shade() {
    let mut r = one(
        "tiles/t.png",
        strip(
            [0xC0, 0xC0, 0xC0, 255],
            [0x40, 0x40, 0x40, 255],
            [0x40, 0x40, 0x40, 255],
        ),
    );
    // Entries: the lightest art color (shade 0), the darkest (3), then a
    // gray 1 and a gray 2.
    r.palettes = vec![palette(
        "mixed",
        [
            PaletteEntry::Rgb([0xC0, 0xC0, 0xC0]),
            PaletteEntry::Rgb([0x40, 0x40, 0x40]),
            PaletteEntry::Gray(1),
            PaletteEntry::Gray(2),
        ],
    )];
    let art = convert(&r).unwrap();
    assert_eq!(art.palettes["mixed"], 0b10_01_11_00);
}

#[test]
fn a_game_with_only_palettes_still_gets_their_bytes() {
    let mut r = one("tiles/t.png", Vec::new());
    r.images.clear();
    r.palettes = vec![palette("inverted", [3, 2, 1, 0].map(PaletteEntry::Gray))];
    let art = convert(&r).unwrap();
    assert!(art.images.is_empty());
    assert_eq!(art.palettes["inverted"], 0x1B);
}

#[test]
fn a_request_with_nothing_in_it_is_no_art() {
    let art = convert(&ldh_art::Request::default()).unwrap();
    assert_eq!(art, ldh_interp::Art::default());
}

#[test]
fn a_png_the_decoder_refuses_names_its_file_and_feature() {
    let r = one("tiles/t.png", png(8, 8, 8, 0, 1, &[0; 80], &[]));
    let e = convert(&r).unwrap_err();
    assert!(matches!(e, ArtError::Unsupported { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/tiles/t.png");
    let text = e.to_string();
    assert!(
        text.contains("assets/tiles/t.png") && text.contains("interlaced"),
        "{text}"
    );
}

#[test]
fn pixel_text_is_refused_by_name_not_called_a_bad_png() {
    // gbcli reads pixel text by its content; the converter reads PNGs only.
    let text = b"format gbcli-pixels 1\nsize 8 8\n".to_vec();
    let e = convert(&one("tiles/t.pixels", text)).unwrap_err();
    assert!(matches!(e, ArtError::Unsupported { .. }), "{e:?}");
    assert!(e.to_string().contains("pixel text"), "{e}");
    assert!(e.to_string().contains("assets/tiles/t.pixels"), "{e}");
    // A byte-order mark does not hide it.
    let mut marked = "\u{FEFF}".as_bytes().to_vec();
    marked.extend(b"format gbcli-pixels 1\n");
    let e = convert(&one("tiles/t.pixels", marked)).unwrap_err();
    assert!(matches!(e, ArtError::Unsupported { .. }), "{e:?}");
}

#[test]
fn bytes_that_are_no_png_name_their_file() {
    let r = one("tiles/t.png", b"not a png".to_vec());
    let e = convert(&r).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/tiles/t.png"));
}
