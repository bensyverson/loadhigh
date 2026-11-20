//! The converted pictures as the lowering takes them
//! ([`ldh_ir::lir::PictureArt`]), so ldh-lower never sees gbcli's types:
//! each picture's tile data and each cell's tile in it, read through the
//! interpreter's own `ConvertedImage::tile_at`, so the two never read
//! gbcli's tile map two ways. A cell past the image is none, which both
//! executors show blank.

use gbcli_protocol::ImageKind;
use ldh_interp::Art;
use ldh_ir::ast::{AssetData, Program};
use ldh_ir::lir::PictureArt;

/// Every picture of `program` that `art` holds, by name.
pub fn pictures(program: &Program, art: &Art) -> Vec<PictureArt> {
    program
        .assets
        .iter()
        .filter_map(|a| {
            let AssetData::Picture { tiles } = &a.data else {
                return None;
            };
            let image = art.images.get(&a.name)?;
            (image.asset.kind == ImageKind::Bg).then(|| {
                let (w, h) = (u32::from(tiles.width), u32::from(tiles.height));
                let cells = (0..h)
                    .flat_map(|y| (0..w).map(move |x| (x, y)))
                    .map(|(x, y)| image.tile_at(x, y).map(|e| e.index as u16))
                    .collect();
                PictureArt {
                    name: a.name.clone(),
                    tiles: image.data.clone(),
                    cells,
                }
            })
        })
        .collect()
}
