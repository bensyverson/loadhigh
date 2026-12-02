//! Sprite sheets (gbcli's `sheet::check`): whole 8x16 objects, frames in
//! reading order, flips deduplicated, clear units dropped, padding.

use gbcli_protocol::{Flip, ImageKind, ObjectSize, TileEntry};
use ldh_art::{ArtError, FramePad, convert};

use crate::support::{CLEAR, one, rgba_png};

fn entry(index: u32, flip: Flip) -> Option<TileEntry> {
    Some(TileEntry {
        index,
        flip,
        palette: None,
    })
}

/// A sheet of `width` x `height` pixels from the non-clear pixels given as
/// `(x, y, pixel)`.
fn sheet(width: u32, height: u32, dots: &[(u32, u32, [u8; 4])]) -> Vec<u8> {
    let mut px = vec![CLEAR; (width * height) as usize];
    for &(x, y, p) in dots {
        px[(y * width + x) as usize] = p;
    }
    rgba_png(width, height, &px)
}

const L: [u8; 4] = [170, 170, 170, 255];
const B: [u8; 4] = [0, 0, 0, 255];
const D: [u8; 4] = [85, 85, 85, 255];
const W: [u8; 4] = [255, 255, 255, 255];

#[test]
fn a_mirrored_object_is_the_first_one_flipped() {
    // Left object: light at its top-left, black at its top-right; the
    // right object is its mirror.
    let png = sheet(16, 16, &[(0, 0, L), (7, 0, B), (8, 0, B), (15, 0, L)]);
    let art = convert(&one("sprites/s.png", png)).unwrap();
    let s = &art.images["s"];
    assert_eq!(s.asset.kind, ImageKind::Sprites);
    assert_eq!(s.asset.object_size, Some(ObjectSize::Tall));
    assert_eq!((s.asset.width, s.asset.height), (2, 2));
    // One kept object, two tiles.
    assert_eq!(s.asset.tiles, 2);
    assert_eq!(s.asset.frames, Some(1));
    assert_eq!(s.asset.objects, Some(2));
    assert_eq!(s.asset.tile_map, [entry(0, Flip::None), entry(0, Flip::X)]);
    // Both executors draw a sheet through OBP $E4: index = shade.
    assert_eq!(s.asset.obp, Some(0xE4));
    assert_eq!(s.data.len(), 32);
    // Row 0: shade 1 at x0, shade 3 at x7: low plane 0x81, high 0x01.
    assert_eq!(&s.data[..2], [0x81, 0x01]);
    assert!(s.data[2..].iter().all(|&b| b == 0));
}

#[test]
fn a_clear_object_takes_no_tile() {
    let png = sheet(16, 16, &[(0, 0, L), (1, 3, B)]);
    let art = convert(&one("sprites/s.png", png)).unwrap();
    let s = &art.images["s"];
    assert_eq!(s.asset.tile_map, [entry(0, Flip::None), None]);
    assert_eq!(s.asset.objects, Some(1));
    assert_eq!(s.asset.tiles, 2);
}

#[test]
fn a_named_frame_size_cuts_the_sheet_in_frames_and_dedupes_across_them() {
    // 16x16 frames named 8x16: two frames of one object, the same art.
    let png = sheet(16, 16, &[(2, 2, L), (10, 2, L)]);
    let art = convert(&one("sprites/s.8x16.png", png)).unwrap();
    let s = &art.images["s"];
    assert_eq!(s.asset.frames, Some(2));
    assert_eq!(s.asset.objects, Some(1));
    assert_eq!(s.asset.tiles, 2);
    assert_eq!(
        s.asset.tile_map,
        [entry(0, Flip::None), entry(0, Flip::None)]
    );
}

#[test]
fn a_vertical_mirror_is_found_too() {
    // One object over two rows' worth of frames: object 0 has light at its
    // top-left, object 1 at its bottom-left.
    let png = sheet(8, 32, &[(0, 0, L), (0, 31, L)]);
    let art = convert(&one("sprites/s.8x16.png", png)).unwrap();
    let s = &art.images["s"];
    assert_eq!(s.asset.tile_map, [entry(0, Flip::None), entry(0, Flip::Y)]);
}

#[test]
fn a_sheet_of_8x8_frames_is_padded_to_8x16_objects() {
    // An 8x8 frame padded to 8x16: art in the top tile, clear below.
    let png = sheet(8, 8, &[(0, 0, L)]);
    let mut r = one("sprites/d.8x16.png", png);
    r.images[0].pad = Some(FramePad {
        width: 8,
        height: 8,
        padded: 16,
    });
    let art = convert(&r).unwrap();
    let d = &art.images["d"];
    assert_eq!((d.asset.width, d.asset.height), (1, 2));
    assert_eq!(d.asset.tiles, 2);
    assert_eq!(&d.data[..2], [0x80, 0x00]);
    assert!(d.data[2..].iter().all(|&b| b == 0));
}

#[test]
fn each_frame_row_is_padded_under_itself() {
    // Two 8x8 frames stacked: each padded, so 8x32, frames at 0 and 16.
    let png = sheet(8, 16, &[(0, 0, L), (0, 8, B)]);
    let mut r = one("sprites/d.8x16.png", png);
    r.images[0].pad = Some(FramePad {
        width: 8,
        height: 8,
        padded: 16,
    });
    let art = convert(&r).unwrap();
    let d = &art.images["d"];
    assert_eq!((d.asset.width, d.asset.height), (1, 4));
    assert_eq!(d.asset.frames, Some(2));
    assert_eq!(&d.data[..2], [0x80, 0x00]);
    // The second object's top tile starts at byte 32: black at x0.
    assert_eq!(&d.data[32..34], [0x80, 0x80]);
}

#[test]
fn a_sheet_that_is_not_whole_frames_cannot_be_padded() {
    let png = sheet(8, 12, &[(0, 0, L)]);
    let mut r = one("sprites/d.8x16.png", png);
    r.images[0].pad = Some(FramePad {
        width: 8,
        height: 8,
        padded: 16,
    });
    let e = convert(&r).unwrap_err();
    assert!(matches!(e, ArtError::Unpadded { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/sprites/d.8x16.png"), "{e}");
}

#[test]
fn an_opaque_white_pixel_is_refused_by_sheet_and_file() {
    // White, light and dark: the known grays, so white is shade 0, which
    // no sprite can show (index 0 is clear).
    let png = sheet(8, 16, &[(0, 0, W), (1, 0, L), (2, 0, D)]);
    let e = convert(&one("sprites/s.png", png)).unwrap_err();
    assert!(matches!(e, ArtError::OpaqueWhite { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/sprites/s.png"), "{e}");
    assert!(e.to_string().contains("`s`"), "{e}");
}

#[test]
fn all_four_shades_in_a_sheet_are_refused() {
    let png = sheet(8, 16, &[(0, 0, W), (1, 0, L), (2, 0, D), (3, 0, B)]);
    let e = convert(&one("sprites/s.png", png)).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("3 shades"), "{e}");
}

#[test]
fn a_partly_transparent_pixel_is_refused() {
    let png = sheet(8, 16, &[(0, 0, [170, 170, 170, 128])]);
    let e = convert(&one("sprites/s.png", png)).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("partly transparent"), "{e}");
}

#[test]
fn a_frame_that_puts_eleven_objects_on_a_line_is_refused() {
    // 88x16 as one frame: eleven distinct objects side by side.
    let dots: Vec<_> = (0..11u32).map(|n| (n * 8 + n % 8, n / 8, L)).collect();
    let e = convert(&one("sprites/s.png", sheet(88, 16, &dots))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("side by side"), "{e}");
}

#[test]
fn a_height_that_is_no_whole_objects_is_refused() {
    // 8 high with no padding: 8x16 objects need 16.
    let e = convert(&one("sprites/s.png", sheet(8, 8, &[(0, 0, L)]))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
}

#[test]
fn a_frame_size_that_does_not_tile_the_sheet_is_refused() {
    let e = convert(&one("sprites/s.16x16.png", sheet(24, 16, &[(0, 0, L)]))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("tile"), "{e}");
}

#[test]
fn a_size_word_that_is_no_size_is_refused() {
    let e = convert(&one("sprites/s.wide.png", sheet(8, 16, &[(0, 0, L)]))).unwrap_err();
    assert!(matches!(e, ArtError::Limit { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/sprites/s.wide.png"), "{e}");
}

#[test]
fn a_dmg_override_sheet_is_refused_by_the_file_that_asks() {
    let mut r = one("sprites/s.png", sheet(8, 16, &[(0, 0, L)]));
    r.images[0].dmg = Some("assets/sprites/s.dmg.png".to_owned());
    let e = convert(&r).unwrap_err();
    assert!(matches!(e, ArtError::Unsupported { .. }), "{e:?}");
    assert!(e.to_string().contains("assets/sprites/s.dmg.png"), "{e}");
    assert!(e.to_string().contains("override"), "{e}");
}
