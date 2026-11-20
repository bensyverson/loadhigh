//! The converted sprite sheets as the lowering takes them
//! ([`ldh_ir::lir::SheetArt`]), so ldh-lower never sees gbcli's types:
//! each sheet's tile data, its frame size as converted, and each frame's
//! 8x16 objects as the interpreter places them, read by its own
//! `ConvertedImage::frame_objects`, so the two never read gbcli's tile
//! map two ways.
//!
//! A parted sprite's sheet is its slots (09 ▸ Sprite parts; question 783
//! (a)): each slot's unit under the power-on look, the first variant of
//! every part, a blank one 32 clear bytes, and each frame's objects naming
//! its slots' tiles, two a slot, so the cartridge shows the look the
//! interpreter starts in. A part sheet (`sprite.part`) is no sheet of its
//! own.

use gbcli_protocol::ImageKind;
use ldh_interp::{Art, ConvertedImage};
use ldh_ir::ast::{AssetData, Program};
use ldh_ir::lir::{ArtObject, PartsArt, SheetArt, UNIT_BYTES};

/// An object's width in pixels (edition 1's 8x16 objects).
const OBJECT_WIDTH: u32 = 8;

/// Every sprite sheet of `program` that `art` holds, by name, a parted
/// sprite's from its composed art in `parts` (ldh-assets' `parts`).
pub fn sheets(program: &Program, art: &Art, parts: &[PartsArt]) -> Vec<SheetArt> {
    program
        .assets
        .iter()
        .filter_map(|a| {
            let AssetData::Sprite { size, .. } = &a.data else {
                return None;
            };
            if let Some(p) = parts.iter().find(|p| p.name == a.name) {
                return Some(parted(p));
            }
            let image = art.images.get(&a.name)?;
            (image.asset.kind == ImageKind::Sprites)
                .then(|| sheet(&a.name, image, (size.width, size.height)))
        })
        .collect()
}

fn sheet(name: &str, image: &ConvertedImage, declared: (u16, u16)) -> SheetArt {
    let ow = OBJECT_WIDTH as i32;
    let size = image.frame_px(declared, ow);
    let frames = image.asset.frames.unwrap_or(1).max(1);
    let frame = |f: u32| {
        image
            .frame_objects(f, size, ow)
            .into_iter()
            .map(|o| ArtObject {
                dx: o.dx as u16,
                dy: o.dy as u16,
                tile: o.tile as u16,
                flip_x: o.flip_x,
                flip_y: o.flip_y,
            })
            .collect()
    };
    SheetArt {
        name: name.to_owned(),
        tiles: image.data.clone(),
        width: size.0 as u16,
        height: size.1 as u16,
        frames: (0..frames).map(frame).collect(),
    }
}

/// A parted sprite's slots as a sheet, under the power-on look.
fn parted(p: &PartsArt) -> SheetArt {
    let first = vec![0; p.variants.len()];
    let mut tiles = Vec::with_capacity(p.slots.len() * UNIT_BYTES);
    for slot in 0..p.slots.len() {
        match p.entry(slot, &first) {
            Some(u) => tiles.extend_from_slice(p.unit(u)),
            None => tiles.extend_from_slice(&[0; UNIT_BYTES]),
        }
    }
    let frames = p
        .frames
        .iter()
        .map(|f| {
            f.iter()
                .map(|o| ArtObject {
                    dx: o.dx,
                    dy: o.dy,
                    tile: 2 * o.slot,
                    flip_x: false,
                    flip_y: false,
                })
                .collect()
        })
        .collect();
    SheetArt {
        name: p.name.clone(),
        tiles,
        width: p.width,
        height: p.height,
        frames,
    }
}
