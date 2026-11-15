//! The program's sprites (04 §7 ▸ Sprites; 09 ▸ Shared types across the
//! seam: video-memory placement is the lowering's): each kind's sheet, from
//! the art the host converted, its tiles placed past the game font's
//! glyphs (a glyph's number is its tile, tile 0 is kept blank, and the
//! background and objects share the `$8000` block), and the shadow OAM phase 6 builds, 160 bytes
//! on a page past the write queue, which DMA copies from (06 ▸ Memory
//! layout). A kind whose sheet the host gave no art for draws nothing, as
//! the interpreter draws nothing for an image it was not given (ldh-interp
//! oam.rs ▸ table).

use ldh_ir::lir::{FIRST_GLYPH, Object, Sheet, SheetArt, Sprites, Symbol};
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;

/// The shadow OAM's bytes: 4 an object.
fn oam_bytes(profile: &Profile) -> u16 {
    u16::from(profile.oam.sprites) * 4
}

fn unsupported(what: String) -> LowerError {
    LowerError::Unsupported {
        what,
        at: String::new(),
    }
}

/// The sprites of `m` from `art`, the font taking `glyphs` tiles; None
/// when no kind draws a sheet whose art was given.
pub(crate) fn place(
    m: &Model<'_>,
    art: &[SheetArt],
    glyphs: usize,
    profile: &Profile,
) -> Result<Option<Sprites>, LowerError> {
    let mut sheets: Vec<&SheetArt> = Vec::new();
    let kinds: Vec<Option<usize>> = m
        .kinds
        .iter()
        .map(|k| {
            let a = m.p.kinds[k.index()].sprite?;
            let name = &m.p.assets[a.index()].name;
            let sheet = art.iter().find(|s| &s.name == name)?;
            Some(match sheets.iter().position(|s| s.name == *name) {
                Some(i) => i,
                None => {
                    sheets.push(sheet);
                    sheets.len() - 1
                }
            })
        })
        .collect();
    if sheets.is_empty() {
        return Ok(None);
    }
    let block = usize::from(profile.vram.tiles_per_map);
    let tile_bytes = usize::from(profile.vram.tile_bytes);
    // Past the blank tile and the glyphs (1 to `glyphs`), on an even tile
    // for 8x16 objects: 2 at the least.
    let first = (usize::from(FIRST_GLYPH) + glyphs).next_multiple_of(2);
    let mut tiles = Vec::new();
    let mut placed = Vec::new();
    for s in &sheets {
        let base = first + tiles.len() / tile_bytes;
        let count = s.tiles.len().div_ceil(tile_bytes).next_multiple_of(2);
        if base + count > block {
            return Err(unsupported(format!(
                "sprite tiles past the {block} the object block holds ({glyphs} glyphs, then the sheets from tile {first}; sheet `{}` ends at tile {})",
                s.name,
                base + count
            )));
        }
        // The frame's corner is 8 pixels left of and 16 above OAM's
        // origin, and phase 6 adds those to a byte.
        if s.width > 248 || s.height > 240 {
            return Err(unsupported(format!(
                "a sprite frame of {}x{} (sheet `{}`; phase 6 places a frame of at most 248x240)",
                s.width, s.height, s.name
            )));
        }
        let mut data = s.tiles.clone();
        data.resize(count * tile_bytes, 0);
        tiles.extend(data);
        let frames = s
            .frames
            .iter()
            .map(|f| {
                f.iter()
                    .map(|o| {
                        if o.tile % 2 != 0 {
                            return Err(LowerError::Internal(format!(
                                "sheet `{}`: an 8x16 object's top tile {} is odd",
                                s.name, o.tile
                            )));
                        }
                        Ok(Object {
                            dx: o.dx,
                            dy: o.dy,
                            tile: (base + usize::from(o.tile)) as u8,
                            flip_x: o.flip_x,
                            flip_y: o.flip_y,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        if frames.len() > 255 {
            return Err(unsupported(format!(
                "a sprite of more than 255 frames (sheet `{}`)",
                s.name
            )));
        }
        placed.push(Sheet {
            name: s.name.clone(),
            width: s.width,
            height: s.height,
            frames,
        });
    }
    Ok(Some(Sprites {
        first_tile: first as u16,
        tiles,
        sheets: placed,
        kinds,
        screen_width: profile.screen.width_px(),
        screen_height: profile.screen.height_px(),
        objects: profile.oam.sprites,
    }))
}

/// The shadow OAM of `sprites`, `wOAM`, on the first page from `end` that
/// keeps it on one side of WRAM's halves (the emitter's WRAM0 and WRAMX),
/// its symbol added to `symbols`; returns the new end, `end` itself with
/// no sprites.
pub(crate) fn shadow_oam(
    sprites: Option<&Sprites>,
    profile: &Profile,
    symbols: &mut Vec<Symbol>,
    end: u16,
) -> Result<u16, LowerError> {
    if sprites.is_none() {
        return Ok(end);
    }
    let page = u32::from(profile.ram_page);
    let wram = profile.wram;
    let half = wram.start() + wram.len() / 2;
    let bytes = u32::from(oam_bytes(profile));
    let mut at = u32::from(end).div_ceil(page) * page;
    if at < u32::from(half) && at + bytes > u32::from(half) {
        at = u32::from(half);
    }
    let new_end = at + bytes;
    if new_end + u32::from(profile.stack_bytes) > u32::from(wram.end()) + 1 {
        return Err(unsupported(
            "a program whose state, write queue and shadow OAM overrun WRAM".into(),
        ));
    }
    symbols.push(Symbol {
        name: "wOAM".into(),
        address: at as u16,
        bytes: bytes as u16,
    });
    Ok(new_end as u16)
}
