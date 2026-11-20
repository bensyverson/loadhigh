//! The converted fixed fonts as the lowering takes them
//! ([`ldh_ir::lir::FontArt`]), so ldh-lower never sees gbcli's types: each
//! glyph's key and rows, as gbcli's `FontAsset` holds them.

use ldh_interp::Art;
use ldh_ir::ast::{AssetData, FontWidth, Program};
use ldh_ir::lir::{FontArt, FontArtGlyph};

/// Every fixed font of `program` that `art` holds, by name.
pub fn fonts(program: &Program, art: &Art) -> Vec<FontArt> {
    program
        .assets
        .iter()
        .filter(|a| {
            matches!(
                a.data,
                AssetData::Font {
                    width: FontWidth::Fixed
                }
            )
        })
        .filter_map(|a| {
            let font = art.fonts.get(&a.name)?;
            Some(FontArt {
                name: a.name.clone(),
                glyphs: font
                    .glyphs
                    .iter()
                    .map(|g| FontArtGlyph {
                        key: g.key.clone(),
                        rows: g.rows,
                    })
                    .collect(),
            })
        })
        .collect()
}
