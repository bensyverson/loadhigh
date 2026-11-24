//! `stamp`'s art as both executors read it (04 §7 ▸ Canvases, Revision
//! 1860): a frame's objects baked into pixel rows, flips applied, shade 0
//! left as it is, and everything past the sprite's declared frame clear.

use ldh_ir::lir::{ArtObject, bake_frame};

fn object(dx: u16, dy: u16, tile: u16) -> ArtObject {
    ArtObject {
        dx,
        dy,
        tile,
        flip_x: false,
        flip_y: false,
    }
}

/// Two tiles (an 8x16 object): row `r` of the top is `(0x80 >> r, 0)`, so
/// a diagonal of shade 1; the bottom's rows are `(0, 0xFF)`, shade 2.
fn tiles() -> Vec<u8> {
    let mut t = Vec::new();
    for r in 0..8 {
        t.extend([0x80u8 >> r, 0]);
    }
    for _ in 0..8 {
        t.extend([0, 0xFF]);
    }
    t
}

#[test]
fn an_object_bakes_to_its_rows_in_tile_data_order() {
    let baked = bake_frame(&tiles(), &[object(0, 0, 0)], 16, (8, 16));
    assert_eq!(baked.len(), 1);
    assert_eq!((baked[0].dx, baked[0].dy), (0, 0));
    assert_eq!(baked[0].rows.len(), 32);
    assert_eq!(&baked[0].rows[..4], &[0x80, 0, 0x40, 0]);
    assert_eq!(&baked[0].rows[16..20], &[0, 0xFF, 0, 0xFF]);
}

#[test]
fn flips_turn_the_object_before_it_is_baked() {
    let x = ArtObject {
        flip_x: true,
        ..object(0, 0, 0)
    };
    let baked = bake_frame(&tiles(), &[x], 16, (8, 16));
    assert_eq!(&baked[0].rows[..4], &[0x01, 0, 0x02, 0]);
    let y = ArtObject {
        flip_y: true,
        ..object(0, 0, 0)
    };
    let baked = bake_frame(&tiles(), &[y], 16, (8, 16));
    // Row 0 of a y-flipped object is its row 15, the bottom tile's last.
    assert_eq!(&baked[0].rows[..2], &[0, 0xFF]);
    // Its row 15 is the top tile's first row.
    assert_eq!(&baked[0].rows[30..], &[0x80, 0]);
}

#[test]
fn a_frame_padded_past_its_declared_height_is_cut_at_the_declared() {
    // 8x12 declared: the object's rows 12 to 15 are padding.
    let baked = bake_frame(&tiles(), &[object(0, 0, 0)], 16, (8, 12));
    assert_eq!(baked[0].rows.len(), 24);
    // An object that starts at the declared height is dropped.
    let low = bake_frame(&tiles(), &[object(0, 12, 0)], 16, (8, 12));
    assert!(low.is_empty());
    // One that starts above it keeps only what is inside.
    let low = bake_frame(&tiles(), &[object(0, 8, 0)], 16, (8, 12));
    assert_eq!(low[0].rows.len(), 8);
}

#[test]
fn a_frame_padded_past_its_declared_width_is_cut_at_the_declared() {
    // 12 wide declared: the second column keeps its first 4 pixels.
    let baked = bake_frame(&tiles(), &[object(8, 0, 0)], 16, (12, 16));
    assert_eq!(baked[0].rows[0], 0x80 & 0xF0);
    assert_eq!(baked[0].rows[17], 0xF0, "the bottom's high plane");
    let gone = bake_frame(&tiles(), &[object(12, 0, 0)], 16, (12, 16));
    assert!(gone.is_empty());
}

#[test]
fn an_object_with_nothing_left_is_dropped_and_a_missing_tile_is_clear() {
    let blank = bake_frame(&[], &[object(0, 0, 0)], 16, (8, 16));
    assert!(blank.is_empty(), "no tile data is all shade 0");
    // Flipped, row 0's one pixel is at x 7 of the object; at dx 7 of a
    // frame 8 wide and 1 high that is x 14, past the frame: nothing left.
    let x = ArtObject {
        flip_x: true,
        ..object(7, 0, 0)
    };
    let cut = bake_frame(&tiles(), &[x], 16, (8, 1));
    assert!(cut.is_empty(), "{cut:?}");
}

#[test]
fn an_8x8_object_bakes_eight_rows() {
    let baked = bake_frame(&tiles(), &[object(0, 0, 0)], 8, (8, 8));
    assert_eq!(baked[0].rows.len(), 16);
    let flipped = bake_frame(
        &tiles(),
        &[ArtObject {
            flip_y: true,
            ..object(0, 0, 0)
        }],
        8,
        (8, 8),
    );
    // Row 0 of an 8x8 y-flipped object is its row 7.
    assert_eq!(&flipped[0].rows[..2], &[0x01, 0]);
}
