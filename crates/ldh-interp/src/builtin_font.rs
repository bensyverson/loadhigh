//! The built-in game font as a converted font (ldh-std's `font`): what a
//! program draws in when its `game` names no `font:` (04 ▸ Which font).

use std::sync::OnceLock;

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};

/// The built-in font, every glyph 8 wide as a fixed font's are.
pub(crate) fn builtin() -> &'static FontAsset {
    static FONT: OnceLock<FontAsset> = OnceLock::new();
    FONT.get_or_init(|| FontAsset {
        source: "ldh-std".into(),
        label: "Builtin".into(),
        fixed: true,
        glyphs: ldh_std::font::glyphs()
            .map(|(c, rows)| FontGlyph {
                key: c.to_string(),
                width: 8,
                rows,
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    })
}
