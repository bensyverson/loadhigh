//! The shade table's ldh half (project/2026-11-21-dmg-shade-table.md ▸
//! 3): each palette's BGP byte built from gbcli's per-color answer, not
//! read from gbcli's own palette byte — a gray entry is its shade,
//! white 0 to black 3, whatever the rule made of its color, and a hex
//! entry takes its color's answer — so `normal` is `$E4` and `inverted`
//! `$1B` under every rule: the ruling that palette grays are shades
//! while an art color is a color. ldh holds no copy of the shade rule:
//! gbcli answers every color (`ImagesMade::color_shades`), pinned ones
//! included.

use std::collections::BTreeMap;

use gbcli_protocol::{ColorShade, Rgb555};
use ldh_ir::ast::PaletteColor;

use crate::convert::AssetError;
use crate::plan::PlannedPalette;

/// gbcli's answers by color, refusing two shades for one color: the
/// answer covers every art color and every named palette's, each color
/// once (`Shading::color_shades`, gbcli crates/build/src/images/
/// shades.rs).
pub(crate) fn answered(shades: &[ColorShade]) -> Result<BTreeMap<Rgb555, u8>, AssetError> {
    let mut answered = BTreeMap::new();
    for s in shades {
        if answered.insert(s.color, s.shade).is_some() {
            return Err(AssetError::Mismatch(format!(
                "gbcli answered two shades for the color {}",
                color_hex(s.color)
            )));
        }
    }
    Ok(answered)
}

/// One palette's BGP byte, entry i's shade in bits 2i and 2i+1 (09 ▸
/// Palettes): a gray entry is its shade — the grays go to gbcli as its
/// known gray colors, GBC needing a color there, and its answer for one
/// is ignored — and a hex entry its color's answer.
pub(crate) fn byte_of(
    palette: &PlannedPalette,
    answered: &BTreeMap<Rgb555, u8>,
) -> Result<u8, AssetError> {
    let mut byte = 0;
    for (i, c) in palette.colors.iter().enumerate() {
        let shade = match *c {
            PaletteColor::Gray(s) => s.min(3),
            PaletteColor::Rgb(rgb) => *answered
                .get(&Rgb555::from_rgb888(rgb[0], rgb[1], rgb[2]))
                .ok_or_else(|| {
                AssetError::Mismatch(format!(
                    "gbcli answered no shade for the color {} of palette `{}`",
                    color_hex(Rgb555::from_rgb888(rgb[0], rgb[1], rgb[2])),
                    palette.name
                ))
            })?,
        };
        byte |= shade << (2 * i);
    }
    Ok(byte)
}

/// A color as the build's listing prints it and an author pins it: the
/// RGB555 drawn as the hardware shows it, which truncates back to the
/// same five bits a channel, so a pasted `shade` line pins the color the
/// rule decided.
pub fn color_hex(c: Rgb555) -> String {
    let [r, g, b] = c.to_rgb888();
    format!("#{r:02x}{g:02x}{b:02x}")
}
