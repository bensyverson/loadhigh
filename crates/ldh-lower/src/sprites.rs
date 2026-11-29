//! The program's sprites (04 §7 ▸ Sprites; 09 ▸ Shared types across the
//! seam: video-memory placement is the lowering's): each kind's sheet, from
//! the art the host converted, its tiles placed from object tile 0 (the
//! objects' own block, `$8000-$87FF`; the background's ids are numbered
//! apart, past the blank tile and the font, and lie at `$8800-$97FF`: 06 ▸
//! Memory layout ▸ VRAM, Revision 1927), and the shadow OAM phase 6 builds,
//! 160 bytes on a page past the write queue, which DMA copies from (06 ▸
//! Memory layout). A kind whose sheet the host gave no art for draws nothing, as
//! the interpreter draws nothing for an image it was not given (ldh-interp
//! oam.rs ▸ table).

use ldh_ir::lir::{Object, PartsArt, Sheet, SheetArt, SpriteParts, Sprites, Symbol};
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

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

/// The sprites of `m` from `art`; None when no kind draws a sheet whose
/// art was given. A parted sprite whose
/// composed art `parts` holds keeps it, with its look's word and the
/// scenes that hold it (sprite_looks.rs), for its slots' stream.
pub(crate) fn place(
    m: &Model<'_>,
    statics: &Statics,
    art: &[SheetArt],
    parts: &[PartsArt],
    profile: &Profile,
) -> Result<Option<Sprites>, LowerError> {
    let mut sheets: Vec<&SheetArt> = Vec::new();
    // The place's order is the stream's: each kind's sprite, in kind
    // declaration order, once (ldh-ir's `sprite_order`), a kind whose
    // sprite has no art left out.
    let mut at: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for a in ldh_ir::ast::sprite_order(m.p) {
        let name = &m.p.assets[a.index()].name;
        let Some(sheet) = art.iter().find(|s| &s.name == name) else {
            continue;
        };
        at.insert(a.index(), sheets.len());
        sheets.push(sheet);
    }
    let kinds: Vec<Option<usize>> = m
        .kinds
        .iter()
        .map(|k| {
            let a = m.p.kinds[k.index()].sprite?;
            at.get(&a.index()).copied()
        })
        .collect();
    if sheets.is_empty() {
        return Ok(None);
    }
    // An object names its tile in a byte, so 256 ids; the ids from
    // `object_tiles` up read the background's own tile data, which
    // `share_ids` keeps free of it.
    let block = usize::from(profile.vram.object_ids);
    let tile_bytes = usize::from(profile.vram.tile_bytes);
    // From tile 0, an even tile for 8x16 objects: the block is the
    // objects' alone, so no tile is kept blank in it.
    let first = 0usize;
    let mut tiles = Vec::new();
    let mut placed = Vec::new();
    let mut parted = Vec::new();
    for s in &sheets {
        let base = first + tiles.len() / tile_bytes;
        let count = s.tiles.len().div_ceil(tile_bytes).next_multiple_of(2);
        if base + count > block {
            return Err(unsupported(format!(
                "sprite tiles past the {block} an object can address (the sheets from object tile 0; sheet `{}` ends at tile {})",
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
        if let Some(pa) = parts.iter().find(|p| p.name == s.name) {
            parted.push(sprite_parts(m, statics, pa, base as u16)?);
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
        parts: parted,
    }))
}

/// Refuses a program whose object tiles run past the objects' own block
/// of `object_tiles` where the background's ids do too: object id `n` of
/// that block's end or more reads the data of background id `n`, so the
/// two may share only if the background stops short of it. `background_end`
/// is the one past the background's last id (blank tile, font, maps,
/// pictures, canvases).
pub(crate) fn share_ids(
    sprites: Option<&Sprites>,
    background_end: usize,
    profile: &Profile,
) -> Result<(), LowerError> {
    let Some(s) = sprites else {
        return Ok(());
    };
    let own = usize::from(profile.vram.object_tiles);
    let tile_bytes = usize::from(profile.vram.tile_bytes);
    let end = usize::from(s.first_tile) + s.tiles.len() / tile_bytes;
    if end > own && background_end > own {
        return Err(unsupported(format!(
            "sprite tiles past the {own} the object block holds ({end} object tiles) beside background tiles past id {}: object ids from {own} up read the background's own tiles, so a program with more than {own} sprite tiles keeps its background (blank tile, font, maps, pictures, canvases) to {own} tiles",
            own - 1
        )));
    }
    Ok(())
}

/// Parted sprite `pa` on the ROM, its slots from tile `first_tile`.
fn sprite_parts(
    m: &Model<'_>,
    statics: &Statics,
    pa: &PartsArt,
    first_tile: u16,
) -> Result<SpriteParts, LowerError> {
    let asset = (m.p.assets.iter())
        .position(|a| a.name == pa.name)
        .ok_or_else(|| LowerError::Internal(format!("parts of no sprite `{}`", pa.name)))?;
    let sprite = crate::sprite_looks::parted(m.p)
        .iter()
        .position(|&a| a == asset)
        .ok_or_else(|| LowerError::Internal(format!("sprite `{}` has no parts", pa.name)))?;
    let name = crate::sprite_looks::word_name(m.p, asset);
    let word = (statics.words.iter())
        .find(|w| w.name == name)
        .ok_or_else(|| LowerError::Internal(format!("no word {name}")))?
        .address;
    if pa.variants.len() > 8 || pa.variants.iter().any(|&v| v > 255) {
        return Err(unsupported(format!(
            "sprite `{}`: more than 8 parts or a part of more than 255 variants",
            pa.name
        )));
    }
    if (0..pa.variants.len()).any(|i| pa.part_tiles(i) > 255) {
        return Err(unsupported(format!(
            "sprite `{}`: a part drawing in more than 127 slots",
            pa.name
        )));
    }
    if !first_tile.is_multiple_of(2) {
        return Err(LowerError::Internal(format!(
            "sprite `{}`: parted slots from tile {first_tile}, not 32-byte aligned",
            pa.name
        )));
    }
    let held = (0..m.scenes.len())
        .map(|si| crate::sprite_looks::held(m, &statics.groups, si, asset))
        .collect();
    Ok(SpriteParts {
        sprite: sprite as u8,
        word,
        first_tile,
        held,
        art: pa.clone(),
    })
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
    let at = u32::from(end).div_ceil(page) * page;
    let at = crate::statics::off_half(at, bytes, half);
    let new_end = at + bytes;
    if new_end + u32::from(profile.stack_bytes) > u32::from(wram.end()) + 1 {
        return Err(crate::overrun::error(
            crate::overrun::Failed {
                what: "a program whose state, write queue and shadow OAM overrun WRAM",
                region: "shadow OAM",
                need: bytes,
                start: at,
                end: u32::from(end),
                symbols,
                at: String::new(),
            },
            profile,
        ));
    }
    symbols.push(Symbol {
        name: "wOAM".into(),
        address: at as u16,
        bytes: bytes as u16,
    });
    Ok(new_end as u16)
}
