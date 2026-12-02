//! Fonts, read by gbcli's own `.yaff` reader and shaped as gbcli's `assets`
//! op answers a request that names no glyphs (`gbcli-build`'s
//! `images/fonts.rs`): every glyph of the file in file order, drawn, with
//! the labels stem its file name gives and whether every glyph is 8 wide.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};

use crate::convert::label;
use crate::error::ArtError;
use crate::request::FontIn;

/// `font` read and converted.
pub(crate) fn convert(font: &FontIn) -> Result<FontAsset, ArtError> {
    let refused = |why: String| ArtError::Font {
        file: font.file.clone(),
        why,
    };
    let text = std::str::from_utf8(&font.bytes)
        .map_err(|_| refused("this is not UTF-8; a YAFF file is UTF-8 text".into()))?;
    let read = gbcli_font::read(text)
        .map_err(|e| refused(format!("line {}: {} ({})", e.line, e.message, e.remedy)))?;
    let file = font.font.rsplit('/').next().unwrap_or(&font.font);
    let stem = file.split('.').next().unwrap_or(file);
    Ok(FontAsset {
        source: font.font.clone(),
        label: label(stem),
        fixed: read.fixed(),
        glyphs: read
            .glyphs
            .iter()
            .map(|g| FontGlyph {
                key: g.key.text(),
                width: g.width,
                rows: g.rows,
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    })
}
