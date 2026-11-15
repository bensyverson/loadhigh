//! The converted sprite sheets as the lowering takes them
//! ([`ldh_ir::lir::SheetArt`]), so ldh-lower never sees gbcli's types:
//! each sheet's tile data, its frame size as converted, and each frame's
//! 8x16 objects in the order the interpreter places them (rows top to
//! bottom, each left to right, a clear unit left out; ldh-interp oam.rs ▸
//! frame_objects, whose reading of gbcli's tile map this repeats).

use gbcli_protocol::{Flip, ImageKind};
use ldh_interp::{Art, ConvertedImage};
use ldh_ir::lir::{ArtObject, SheetArt};

/// An object's width in pixels (edition 1's 8x16 objects).
const OBJECT_WIDTH: u32 = 8;

/// Every sprite sheet of `art`, by name.
pub fn sheets(art: &Art) -> Vec<SheetArt> {
    art.images
        .iter()
        .filter(|(_, i)| i.asset.kind == ImageKind::Sprites)
        .map(|(name, image)| sheet(name, image))
        .collect()
}

fn sheet(name: &str, image: &ConvertedImage) -> SheetArt {
    let frames = image.asset.frames.unwrap_or(1).max(1);
    let cols = image.asset.width / frames;
    let tall = image.object_tiles();
    let rows = image.asset.height / tall;
    let frame = |f: u32| {
        let mut out = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                let Some(e) = image.tile_at(f * cols + c, r) else {
                    continue;
                };
                out.push(ArtObject {
                    dx: (c * OBJECT_WIDTH) as u16,
                    dy: (r * tall * 8) as u16,
                    tile: e.index as u16,
                    flip_x: matches!(e.flip, Flip::X | Flip::Xy),
                    flip_y: matches!(e.flip, Flip::Y | Flip::Xy),
                });
            }
        }
        out
    };
    SheetArt {
        name: name.to_owned(),
        tiles: image.data.clone(),
        width: (cols * OBJECT_WIDTH) as u16,
        height: (image.asset.height * 8) as u16,
        frames: (0..frames).map(frame).collect(),
    }
}
