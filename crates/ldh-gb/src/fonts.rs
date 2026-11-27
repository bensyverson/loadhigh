//! Declared fixed fonts (04 §7 ▸ Fonts in text; 09 ▸ Fonts, Where glyphs
//! live): each font run's tiles, loaded at power-on with the display off
//! at its glyph numbers (glyph n is background id n, rv121 F1, lying where
//! LCDC bit 4 clear puts it: ldh-ir `lir::background_address`; stored as rows, each
//! written to both bit planes, font_rows.asm), and each run's remap
//! table for [`ldh_ir::lir::TextPiece::Remap`] (fonts.asm ▸ TextRemap).

use ldh_ir::lir::{Program, TextPiece, background_runs};

use crate::asm::{Asm, hex};
use crate::banks::Unit;

/// fonts.asm, embedded where a declared font's tiles load or a remap runs.
pub(crate) const FONTS: &str = include_str!("fonts.asm");

/// font_rows.asm, embedded where a run's tiles load as stored rows.
pub(crate) const ROWS: &str = include_str!("font_rows.asm");

/// The bytes of one tile.
const TILE_BYTES: u32 = ldh_ir::lir::TILE_BYTES as u32;
/// The rows stored for one tile (each written to both bit planes).
const ROWS_PER_TILE: usize = 8;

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
pub(crate) fn has_remap(p: &Program) -> bool {
    crate::text::ops(p).any(|op| {
        op.text_pieces()
            .is_some_and(|ps| ps.iter().any(|x| matches!(x, TextPiece::Remap { .. })))
    })
}

/// Whether fonts.asm is needed: only a remap calls it, and it reads the
/// text layer's `hTextPtr`, which a program that loads tiles but draws no
/// text (its saved glyphs numbered) has no queue to define.
pub(crate) fn any(p: &Program) -> bool {
    has_remap(p)
}

/// A run's tiles as the rows stored once each, when ink is in both bit
/// planes of every row (what the lowering makes of a converted font), so
/// a glyph takes 8 bytes of ROM0 and font_rows.asm writes each row twice;
/// None for a tile with different planes, which is stored whole.
fn rows(tiles: &[u8]) -> Option<Vec<u8>> {
    tiles
        .chunks(2)
        .all(|p| p[0] == p[1])
        .then(|| tiles.iter().step_by(2).copied().collect())
}

/// Whether some run's tiles load as stored rows (font_rows.asm).
pub(crate) fn needs_rows(p: &Program) -> bool {
    p.fonts
        .iter()
        .any(|r| !r.tiles.is_empty() && rows(&r.tiles).is_some())
}

/// Whether the font data section is needed.
fn has_data(p: &Program) -> bool {
    has_tiles(p) || has_remap(p)
}

/// ProgramInit's part, the display off: each run's tiles into video
/// memory at its first glyph's tile, in a banked program with the run's
/// bank mapped around the copy and the caller's mapped again after (as
/// tilesets.rs does).
pub(crate) fn init(a: &mut Asm, p: &Program) {
    let banked = a.bank.banked();
    for (i, run) in p.fonts.iter().enumerate() {
        if run.tiles.is_empty() {
            continue;
        }
        if banked {
            a.op("ldh a, [hCurBank]");
            a.op("push af");
            a.op(format!("ld a, BANK({})", tiles_label(i)));
            a.op("ldh [hCurBank], a");
            a.op("ld [rROMB0], a");
        }
        a.op(format!("ld hl, {}", tiles_label(i)));
        // A run whose glyph ids cross 127 and 128 lies in two places; HL
        // carries on from one copy to the next.
        let tiles = run.tiles.len() / TILE_BYTES as usize;
        let stored = rows(&run.tiles);
        for (address, _, n) in background_runs(run.first, tiles) {
            a.op(format!("ld de, {}", hex(address)));
            match &stored {
                Some(_) => {
                    a.op(format!("ld bc, {}", n * ROWS_PER_TILE));
                    a.op("call CopyRows2bpp");
                }
                None => {
                    a.op(format!("ld bc, {}", n * TILE_BYTES as usize));
                    a.op("call CopyTiles");
                }
            }
        }
        if banked {
            a.op("pop af");
            a.op("ldh [hCurBank], a");
            a.op("ld [rROMB0], a");
        }
    }
}

/// Each run's tiles, in bank 1 where the layout is unbanked (ROM0 is the
/// scarcer; bank 1 is mapped from power-on, as for a tileset's tiles),
/// else a unit the plan places in a switchable bank, and each run's remap
/// table, which a text reads in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !has_data(p) {
        return;
    }
    for (i, run) in p.fonts.iter().enumerate() {
        if run.tiles.is_empty() {
            continue;
        }
        let owner = format!("font tiles {i}");
        if a.bank.banked() {
            a.unit_section((file, 1, &owner), "ROMX", Unit::FontTiles(i));
        } else {
            a.section(file, 1, &owner, crate::rom0::BANK1);
        }
        a.label(format!("{}:", tiles_label(i)));
        let stored = rows(&run.tiles).unwrap_or_else(|| run.tiles.clone());
        for row in stored.chunks(16) {
            let bytes: Vec<String> = row.iter().map(u8::to_string).collect();
            a.op(format!("db {}", bytes.join(", ")));
        }
    }
    if has_remap(p) {
        a.section(file, 1, "font data", "ROM0");
        for (i, run) in p.fonts.iter().enumerate() {
            if run.remap.is_empty() {
                continue;
            }
            a.label(format!("{}:", remap_label(i as u8)));
            let bytes: Vec<String> = std::iter::once(run.remap.len() as u8)
                .chain(run.remap.iter().flat_map(|&(f, t)| [f, t]))
                .map(|b| b.to_string())
                .collect();
            a.op(format!("db {}", bytes.join(", ")));
        }
    }
}
