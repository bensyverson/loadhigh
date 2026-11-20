//! The converted fonts as the lowering and the interpreter take them
//! ([`ldh_ir::lir::FontArt`]), so neither sees gbcli's types: each glyph's
//! key, width and rows, as gbcli's `FontAsset` holds them.

use ldh_interp::Art;
use ldh_ir::ast::{AssetData, FontWidth, Program};
use ldh_ir::lir::{FontArt, FontArtGlyph};

/// Every fixed font of `program` that `art` holds, by name.
pub fn fonts(program: &Program, art: &Art) -> Vec<FontArt> {
    of_width(program, art, FontWidth::Fixed)
}

/// Every variable font of `program` that `art` holds, by name: what the
/// interpreter lays a text in one out by (its placement's `fonts`).
pub fn variable_fonts(program: &Program, art: &Art) -> Vec<FontArt> {
    of_width(program, art, FontWidth::Variable)
}

fn of_width(program: &Program, art: &Art, width: FontWidth) -> Vec<FontArt> {
    program
        .assets
        .iter()
        .filter(|a| matches!(a.data, AssetData::Font { width: w } if w == width))
        .filter_map(|a| {
            let font = art.fonts.get(&a.name)?;
            Some(FontArt {
                name: a.name.clone(),
                glyphs: font
                    .glyphs
                    .iter()
                    .map(|g| FontArtGlyph {
                        key: g.key.clone(),
                        width: g.width,
                        rows: g.rows,
                    })
                    .collect(),
            })
        })
        .collect()
}
