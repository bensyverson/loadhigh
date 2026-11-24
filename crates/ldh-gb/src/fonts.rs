//! Declared fixed fonts (04 §7 ▸ Fonts in text; 09 ▸ Fonts, Where glyphs
//! live): each font run's tiles, loaded at power-on with the display off
//! at its glyph numbers (glyph n at tile n, rv121 F1), and each run's remap
//! table for [`ldh_ir::lir::TextPiece::Remap`] (fonts.asm ▸ TextRemap).

use ldh_ir::lir::{Program, TextPiece};

use crate::asm::{Asm, hex};

/// fonts.asm, embedded where a declared font's tiles load or a remap runs.
pub(crate) const FONTS: &str = include_str!("fonts.asm");

/// The `$8000` block's first tile, where glyph numbers count from.
const TILE_BLOCK: u32 = 0x8000;
/// The bytes of one tile.
const TILE_BYTES: u32 = 16;

/// Font run `run`'s remap table's label.
pub(crate) fn remap_label(run: u8) -> String {
    format!("FontRemap{run}")
}

fn tiles_label(run: usize) -> String {
    format!("FontTiles{run}")
}

/// Whether a run loads tiles.
pub(crate) fn has_tiles(p: &Program) -> bool {
    p.fonts.iter().any(|r| !r.tiles.is_empty())
}

/// Whether some text remaps its holes' glyphs.
fn has_remap(p: &Program) -> bool {
    crate::text::ops(p).any(|op| {
        op.text_pieces()
            .is_some_and(|ps| ps.iter().any(|x| matches!(x, TextPiece::Remap { .. })))
    })
}

/// Whether fonts.asm is needed.
pub(crate) fn any(p: &Program) -> bool {
    has_tiles(p) || has_remap(p)
}

/// ProgramInit's part, the display off: each run's tiles into video
/// memory at its first glyph's tile.
pub(crate) fn init(a: &mut Asm, p: &Program) {
    for (i, run) in p.fonts.iter().enumerate() {
        if run.tiles.is_empty() {
            continue;
        }
        a.op(format!("ld hl, {}", tiles_label(i)));
        a.op(format!(
            "ld de, {}",
            hex((TILE_BLOCK + TILE_BYTES * u32::from(run.first)) as u16)
        ));
        a.op(format!("ld bc, {}", run.tiles.len()));
        a.op("call CopyTiles");
    }
}

/// Each run's tiles and remap table.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "font data", "ROM0");
    for (i, run) in p.fonts.iter().enumerate() {
        if !run.tiles.is_empty() {
            a.label(format!("{}:", tiles_label(i)));
            for row in run.tiles.chunks(16) {
                let bytes: Vec<String> = row.iter().map(u8::to_string).collect();
                a.op(format!("db {}", bytes.join(", ")));
            }
        }
        if !run.remap.is_empty() {
            a.label(format!("{}:", remap_label(i as u8)));
            let bytes: Vec<String> = std::iter::once(run.remap.len() as u8)
                .chain(run.remap.iter().flat_map(|&(f, t)| [f, t]))
                .map(|b| b.to_string())
                .collect();
            a.op(format!("db {}", bytes.join(", ")));
        }
    }
}
