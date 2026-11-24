//! `stamp(c, s, frame, x, y)`'s art (04 §7 ▸ Canvases, Revision 1860;
//! 05-kernel-draw): a sprite's frames as pixel rows, the one reading the
//! interpreter stamps from and the cartridge's table holds, so the two
//! cannot read an object's flips or the frame's edge two ways.
//!
//! A frame is its objects (the sheet's 8x16 units, [`ArtObject`]), each
//! baked to rows of two bytes, the low bit plane then the high, bit 7 the
//! leftmost pixel, as a tile and a canvas's buffer hold them: a pixel's
//! color index is its ink, and index 0 leaves the canvas alone. The
//! object's flips are applied, and every pixel outside the sprite's
//! *declared* frame is cleared (the sheet's frame is padded to whole
//! objects, so an `8x12` sprite's object has four rows of padding).

use serde::{Deserialize, Serialize};

use super::ArtObject;

/// One stamped sprite's frames.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StampSheet {
    /// The sprite's name.
    pub name: String,
    /// Each frame's objects, clipped at the declared frame.
    pub frames: Vec<Vec<StampObject>>,
}

/// One baked object: where it sits in the frame and its rows, two bytes a
/// pixel row (low plane, high plane), at most 16 rows; an object whose
/// every pixel is clear is not kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StampObject {
    pub dx: u16,
    pub dy: u16,
    pub rows: Vec<u8>,
}

/// A frame's `objects` baked, each `tall` pixel rows (16 for the 8x16
/// objects, 8 for 8x8) of `tiles`, the sheet's 2bpp data, cut at the
/// sprite's `declared` size in pixels; a tile past the data is clear.
pub fn bake_frame(
    tiles: &[u8],
    objects: &[ArtObject],
    tall: usize,
    declared: (u16, u16),
) -> Vec<StampObject> {
    objects
        .iter()
        .filter_map(|o| bake(tiles, o, tall, declared))
        .collect()
}

fn bake(tiles: &[u8], o: &ArtObject, tall: usize, declared: (u16, u16)) -> Option<StampObject> {
    let (w, h) = declared;
    if o.dx >= w || o.dy >= h {
        return None;
    }
    let rows = tall.min(usize::from(h - o.dy));
    // The columns of the object inside the frame, from its left.
    let kept = usize::from(w - o.dx).min(8);
    let columns = if kept >= 8 {
        0xFF
    } else {
        0xFFu8 << (8 - kept)
    };
    let mut out = Vec::with_capacity(rows * 2);
    for r in 0..rows {
        let src = if o.flip_y { tall - 1 - r } else { r };
        let at = (usize::from(o.tile) + src / 8) * 16 + (src % 8) * 2;
        let pair = |i: usize| tiles.get(at + i).copied().unwrap_or(0);
        for plane in [pair(0), pair(1)] {
            let plane = if o.flip_x {
                plane.reverse_bits()
            } else {
                plane
            };
            out.push(plane & columns);
        }
    }
    out.iter().any(|&b| b != 0).then_some(StampObject {
        dx: o.dx,
        dy: o.dy,
        rows: out,
    })
}
