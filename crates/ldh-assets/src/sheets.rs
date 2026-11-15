//! The converted sprite sheets as the lowering takes them
//! ([`ldh_ir::lir::SheetArt`]), so ldh-lower never sees gbcli's types:
//! each sheet's tile data, its frame size as converted, and each frame's
//! 8x16 objects as the interpreter places them, read by its own
//! `ConvertedImage::frame_objects`, so the two never read gbcli's tile
//! map two ways.

use gbcli_protocol::ImageKind;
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
    let ow = OBJECT_WIDTH as i32;
    let (width, height) = image.frame_px(ow);
    let frames = image.asset.frames.unwrap_or(1).max(1);
    let frame = |f: u32| {
        image
            .frame_objects(f, ow)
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
        width: width as u16,
        height: height as u16,
        frames: (0..frames).map(frame).collect(),
    }
}
