//! A framebuffer as pixels: white to black, four shades, nearest-neighbor
//! scaling.

use ldh_interp::Framebuffer;
use ldh_player::{SCREEN_HEIGHT, SCREEN_WIDTH, argb, rgba, shade_gray};

fn fb(shades: Vec<u8>) -> Framebuffer {
    Framebuffer {
        width: SCREEN_WIDTH as u16,
        height: SCREEN_HEIGHT as u16,
        shades,
        missing_glyphs: Vec::new(),
    }
}

/// A screen whose pixel i has shade i mod 4.
fn striped() -> Framebuffer {
    fb((0..SCREEN_WIDTH * SCREEN_HEIGHT)
        .map(|i| (i % 4) as u8)
        .collect())
}

#[test]
fn the_shades_run_from_white_to_black_as_the_shot_png_draws_them() {
    // ldh-assets' png.rs: white for shade 0 to black for shade 3.
    assert_eq!([0, 1, 2, 3].map(shade_gray), [0xFF, 0xAA, 0x55, 0x00]);
    // A shade past 3 draws as 3.
    assert_eq!(shade_gray(9), 0x00);
}

#[test]
fn rgba_is_four_bytes_a_pixel_opaque_in_row_order() {
    let bytes = rgba(&striped());
    assert_eq!(bytes.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);
    assert_eq!(&bytes[0..4], &[0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(&bytes[4..8], &[0xAA, 0xAA, 0xAA, 0xFF]);
    assert_eq!(&bytes[12..16], &[0x00, 0x00, 0x00, 0xFF]);
    // The second row starts at pixel 160, shade 0 (160 % 4 == 0).
    assert_eq!(&bytes[SCREEN_WIDTH * 4..SCREEN_WIDTH * 4 + 4], &[0xFF; 4]);
}

#[test]
fn argb_at_scale_one_is_the_screen_and_at_scale_n_is_blocks() {
    let f = striped();
    let one = argb(&f, 1);
    assert_eq!(one.len(), SCREEN_WIDTH * SCREEN_HEIGHT);
    assert_eq!(one[0], 0x00FF_FFFF);
    assert_eq!(one[1], 0x00AA_AAAA);
    assert_eq!(one[3], 0x0000_0000);

    let three = argb(&f, 3);
    let w = SCREEN_WIDTH * 3;
    assert_eq!(three.len(), w * SCREEN_HEIGHT * 3);
    // Source pixel (1, 0) fills x 3..6 of rows 0..3.
    for y in 0..3 {
        for x in 3..6 {
            assert_eq!(three[y * w + x], 0x00AA_AAAA, "({x}, {y})");
        }
    }
    // Source pixel (0, 1) has shade 0 (160 % 4 == 0) and starts row 3.
    assert_eq!(three[3 * w], 0x00FF_FFFF);
}
