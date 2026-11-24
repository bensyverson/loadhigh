//! What a screen cell draws, as the 16 bytes of the tile the hardware
//! would hold for it: the interpreter's reading of the converted art
//! (frame.rs draws it a pixel at a time), so a host can hold a ROM's tile
//! data to it (`ldh test --on both`).

use gbcli_protocol::FontAsset;
use ldh_ir::ast::{AssetId, Program};

use crate::art::Art;
use crate::screen::Cell;

/// The game font: the game's `font:`, else the one the art holds when it
/// holds one (ldh-std ships no built-in font yet).
pub(crate) fn game_font<'g>(typed: &Program, art: &'g Art) -> Option<&'g FontAsset> {
    match typed.game.as_ref().and_then(|g| g.font) {
        Some(f) => art.fonts.get(&typed.assets[f.index()].name),
        None if art.fonts.len() == 1 => art.fonts.values().next(),
        None => None,
    }
}

/// The font a glyph kept with font `f` draws in: the declared font `f`
/// names, else the game font.
pub(crate) fn font_of<'g>(
    typed: &Program,
    art: &'g Art,
    game: Option<&'g FontAsset>,
    f: Option<AssetId>,
) -> Option<&'g FontAsset> {
    match f {
        Some(f) => art.fonts.get(&typed.assets[f.index()].name),
        None => game,
    }
}

/// The 16 bytes of the 2bpp tile cell `cell` of the screen draws, ink in
/// both planes for a glyph (shade 3, as the framebuffer draws it), a
/// glyph the font lacks and a tile the art does not hold blank. None for
/// a cell with no pixels to compare: a canvas's, which the screen keeps
/// none of, a variable font's owned tile, which the screen holds itself,
/// and a glyph of the built-in game font (a game that names no `font:`),
/// which the ROM has no art for, though the framebuffer borrows the one
/// declared font's when the art holds exactly one (frame.rs).
pub fn cell_tile(typed: &Program, art: &Art, cell: Cell) -> Option<[u8; 16]> {
    let mut out = [0u8; 16];
    match cell {
        Cell::Glyph(_, None) if typed.game.as_ref().is_none_or(|g| g.font.is_none()) => {
            return None;
        }
        Cell::Glyph(ch, f) => {
            let mut key = [0u8; 4];
            let key = ch.encode_utf8(&mut key);
            let font = font_of(typed, art, game_font(typed, art), f);
            if let Some(g) = font.and_then(|f| f.glyphs.iter().find(|g| g.key == *key)) {
                for (i, r) in g.rows.iter().enumerate() {
                    out[2 * i] = *r;
                    out[2 * i + 1] = *r;
                }
            }
        }
        Cell::Tile {
            tiles,
            kind,
            cell16,
            col,
            row,
        } => {
            let image = art.images.get(&typed.assets[tiles.index()].name)?;
            if let Some(e) = image.kind_tile(u32::from(kind), cell16, col, row) {
                copy(&mut out, image.tile(e.index));
            }
        }
        Cell::Picture { picture, col, row } => {
            let image = art.images.get(&typed.assets[picture.index()].name)?;
            if let Some(e) = image.tile_at(u32::from(col), u32::from(row)) {
                copy(&mut out, image.tile(e.index));
            }
        }
        Cell::Canvas { .. } | Cell::Owned(_) => return None,
    }
    Some(out)
}

/// `tile` into `out`, where it holds a whole tile.
fn copy(out: &mut [u8; 16], tile: &[u8]) {
    if tile.len() == 16 {
        out.copy_from_slice(tile);
    }
}
