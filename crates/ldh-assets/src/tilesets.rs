//! The converted tilesets as the lowering takes them
//! ([`ldh_ir::lir::TilesetArt`]), so ldh-lower never sees gbcli's types:
//! each tileset's tiles by kind, read through the interpreter's own
//! `ConvertedImage::kind_tile`, so the two never read gbcli's tile map two
//! ways. A tile the strip does not hold is blank, as the interpreter draws
//! it.

use gbcli_protocol::ImageKind;
use ldh_interp::Art;
use ldh_ir::ast::{AssetData, AssetKind, Program};
use ldh_ir::lir::TilesetArt;

/// The bytes of one tile.
const TILE_BYTES: usize = 16;

/// Every tileset of `program` that a map draws and `art` holds, by name:
/// its tiles by kind, `side` x `side` to a kind where its maps are `cell
/// 8` (side 1) or `cell 16` (side 2). A tileset drawn by maps of two cell
/// sizes takes the first's; the lowering refuses such a program.
pub fn tilesets(program: &Program, art: &Art) -> Vec<TilesetArt> {
    program
        .assets
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            // A tileset: a `tiles` declaration, which an `animtiles` also
            // is by kind but whose data is its frame lists.
            if a.kind != AssetKind::Tiles || matches!(a.data, AssetData::AnimTiles(_)) {
                return None;
            }
            let image = art.images.get(&a.name)?;
            if image.asset.kind != ImageKind::Tiles {
                return None;
            }
            let cell = program.assets.iter().find_map(|m| match &m.data {
                AssetData::Map(d) if d.tileset.index() == i => Some(d.cell),
                _ => None,
            })?;
            let side = (cell / 8).max(1);
            let cell16 = side > 1;
            let mut tiles =
                Vec::with_capacity(a.members.len() * usize::from(side).pow(2) * TILE_BYTES);
            for kind in 0..a.members.len() as u32 {
                for row in 0..side {
                    for col in 0..side {
                        match image.kind_tile(kind, cell16, col, row) {
                            Some(e) => tiles.extend_from_slice(pad(image.tile(e.index))),
                            None => tiles.extend_from_slice(&[0; TILE_BYTES]),
                        }
                    }
                }
            }
            Some(TilesetArt {
                name: a.name.clone(),
                side,
                tiles,
            })
        })
        .collect()
}

/// A tile's 16 bytes, or blank where the data holds none.
fn pad(tile: &[u8]) -> &[u8] {
    if tile.len() == TILE_BYTES {
        tile
    } else {
        &[0; TILE_BYTES]
    }
}
