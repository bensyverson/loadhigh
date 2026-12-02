//! `dmg` override sheets (gbcli's `derive::Version::Override`): color art
//! with a hand-drawn DMG version beside it. The override is what the DMG
//! draws; both images shape the project's shade rule, and the checks name
//! the file they fault.

use gbcli_protocol::Rgb555;
use ldh_art::{ArtError, Override, convert};

use crate::support::{CLEAR, one, rgba_png};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const LIGHT: [u8; 4] = [0xAA, 0xAA, 0xAA, 255];

/// A 16x16 sheet with `dots` painted, the rest clear.
fn sheet(dots: &[(usize, [u8; 4])]) -> Vec<u8> {
    let mut px = vec![CLEAR; 256];
    for &(i, p) in dots {
        px[i] = p;
    }
    rgba_png(16, 16, &px)
}

fn with_override(color: Vec<u8>, over: Vec<u8>) -> ldh_art::Request {
    let mut req = one("sprites/s.16x16.png", color);
    req.images[0].dmg = Some(Override {
        file: "assets/sprites/s.dmg.png".into(),
        bytes: over,
    });
    req
}

#[test]
fn the_override_is_what_the_dmg_draws() {
    // The color sheet's red would be shade 0 (white, which no object can
    // show); the override draws black there.
    let art = convert(&with_override(sheet(&[(0, RED)]), sheet(&[(0, BLACK)]))).unwrap();
    let s = &art.images["s"];
    assert_eq!(
        &s.data[..2],
        [0x80, 0x80],
        "black, shade 3, at the first pixel"
    );
    assert_eq!((s.asset.frames, s.asset.objects), (Some(1), Some(1)));
}

#[test]
fn both_images_shape_the_rule_and_only_the_override_is_art() {
    let art = convert(&with_override(sheet(&[(0, RED)]), sheet(&[(0, BLACK)]))).unwrap();
    let find = |c: [u8; 3]| {
        let key = Rgb555::from_rgb888(c[0], c[1], c[2]);
        *art.shades.iter().find(|s| s.color == key).unwrap()
    };
    // Red is a project color the stretch placed (lightest: shade 0), but
    // the discarded color sheet is not what the DMG draws.
    let (red, black) = (find([255, 0, 0]), find([0, 0, 0]));
    assert_eq!((red.shade, red.art), (0, false), "{red:?}");
    assert_eq!((black.shade, black.art), (3, true), "{black:?}");
}

#[test]
fn an_override_of_another_size_is_refused_naming_it() {
    let small = rgba_png(8, 16, &vec![CLEAR; 128]);
    let e = convert(&with_override(sheet(&[(0, RED)]), small)).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/sprites/s.dmg.png");
}

#[test]
fn a_sheet_and_its_override_clear_in_different_places_are_refused() {
    let e = convert(&with_override(
        sheet(&[(0, RED)]),
        sheet(&[(0, BLACK), (1, BLACK)]),
    ))
    .unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/sprites/s.dmg.png");
}

#[test]
fn a_color_sheet_with_a_partly_transparent_pixel_is_refused_beside_an_override() {
    let e = convert(&with_override(
        sheet(&[(0, [255, 0, 0, 100])]),
        sheet(&[(0, BLACK)]),
    ))
    .unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
}

#[test]
fn a_background_override_converts_its_tiles_and_the_color_image_must_be_opaque() {
    let bg = |a: [u8; 4], b: [u8; 4]| {
        let px: Vec<[u8; 4]> = (0..64).map(|i| if i < 32 { a } else { b }).collect();
        rgba_png(8, 8, &px)
    };
    let mut req = one("bg/b.png", bg(RED, BLACK));
    req.images[0].dmg = Some(Override {
        file: "assets/bg/b.dmg.png".into(),
        bytes: bg(LIGHT, BLACK),
    });
    let art = convert(&req).unwrap();
    // The override's tile: light (shade 1 here, stretched over red's
    // range) over black.
    let plain = convert(&one("bg/b.png", bg(LIGHT, BLACK))).unwrap();
    assert_eq!(art.images["b"].asset.tiles, plain.images["b"].asset.tiles);
    assert_ne!(art.images["b"].data, vec![0; 16]);
    // A clear pixel in the color background is refused: it has no
    // transparency.
    let mut px: Vec<[u8; 4]> = (0..64).map(|i| if i < 32 { RED } else { BLACK }).collect();
    px[0] = CLEAR;
    let clear = rgba_png(8, 8, &px);
    let mut req = one("bg/b.png", clear);
    req.images[0].dmg = Some(Override {
        file: "assets/bg/b.dmg.png".into(),
        bytes: bg(LIGHT, BLACK),
    });
    let e = convert(&req).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
}

#[test]
fn an_override_may_be_pixel_text() {
    let text = "format gbcli-pixels 1\nsize 16 16\ncolor . clear\ncolor k #000000\n\nrows 0 0\n\
                k...............\n................\n................\n................\n\
                ................\n................\n................\n................\n\
                ................\n................\n................\n................\n\
                ................\n................\n................\n................\n";
    let mut req = with_override(sheet(&[(0, RED)]), Vec::new());
    req.images[0].dmg = Some(Override {
        file: "assets/sprites/s.dmg.pixels".into(),
        bytes: text.as_bytes().to_vec(),
    });
    let art = convert(&req).unwrap();
    assert_eq!(&art.images["s"].data[..2], [0x80, 0x80]);
}

#[test]
fn an_override_that_does_not_read_is_refused_naming_it() {
    let e = convert(&with_override(sheet(&[(0, RED)]), b"nope".to_vec())).unwrap_err();
    assert!(matches!(e, ArtError::Undecodable { .. }), "{e:?}");
    assert_eq!(e.file(), "assets/sprites/s.dmg.png");
}
