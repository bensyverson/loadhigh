//! Declared fixed fonts on the ROM (04 §7 ▸ Fonts in text; 09 ▸ Fonts):
//! each font a program draws in is a run of the glyph numbers, the game
//! font's first, each declared font's used glyphs after it, glyph n
//! loaded at tile n from the art a host converted.

use serde::{Deserialize, Serialize};

/// A declared font's converted glyphs, as a host hands them to the
/// lowering (gbcli's `FontAsset`, made by the host so the lowering stays
/// free of gbcli's types).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontArt {
    /// The declaration's name.
    pub name: String,
    pub glyphs: Vec<FontArtGlyph>,
}

/// One converted glyph: its key (one character, or a glyph's name), its
/// width in pixels (1 to 8; how far the pen moves after it, which only a
/// variable font's layout reads), and its 8 rows, row 0 first, bit 7 the
/// leftmost pixel, a set bit ink.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontArtGlyph {
    pub key: String,
    pub width: u8,
    pub rows: [u8; 8],
}

/// One font's run of [`super::Program::font`]: glyph numbers `first` to
/// `first + len - 1`. The first run is the game font's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontRun {
    /// The declared font's name; None for the built-in font.
    pub font: Option<String>,
    pub first: u16,
    pub len: u16,
    /// Each glyph's tile, 16 bytes a glyph in number order, ink in both
    /// bit planes (shade 3, as the interpreter draws ink) and a glyph the
    /// font lacks blank; empty for the built-in font, or when the host gave
    /// no art. Loaded at tile `first` with the display off at power-on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<u8>,
    /// Each game-font glyph number a hole routine writes (a digit, `-`,
    /// `.`, `+` or the space) and this font's number for the same
    /// character, which [`super::TextPiece::Remap`] puts in its place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remap: Vec<(u8, u8)>,
}
