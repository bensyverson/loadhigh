//! Phase 6's view as pixels (07 ▸ Portability: the interpreter hands out a
//! framebuffer, and a host renders it): the screen the drains have landed
//! (screen.rs), drawn line by line from the art a host converted
//! (art.rs). Its size, its maps and its object limits are the target
//! profile's, never a literal 160×144.
//!
//! A line shows the fixed layer where a `hud` or the `messages` box covers
//! it (the second hardware map, a row at its row, as `shown` reads it),
//! else the background at the line's scroll: a raster band's `scroll.x`
//! and `scroll.y` where one names the line, else the camera's; a `show`
//! band's false blanks the line, sprites and all, to shade 0 (question
//! 79 (a)). Then, below a top `hud`'s rows (above its split the cartridge
//! has OBJ off, 05 ▸ HUD), the objects the profile lets the line show, the first
//! `per_line` of the table that cover it, the profile's priority picking
//! which draws where two overlap, a transparent pixel letting the next
//! show through.
//!
//! Shades are the DMG's 0 (white) to 3 (black). The background's and the
//! fixed layer's color index shows the shade the BGP byte of the palette
//! `bg.pal` last set gives it, the identity `$E4` until one is set in the
//! scene, or when the host gave no byte for it (04 §7 ▸ The background's
//! palette); a glyph's ink is index 3 and its paper 0; an object's index
//! is its shade (OBP `$E4`, question 886 (a)); and an `await fade`'s shift
//! lightens every shade toward white (04 §7 ▸ Scene start). A cell never
//! written is index 0, and so, for now, is every pixel of a canvas's
//! cell: the screen keeps no canvas pixels, so a canvas draws blank.

use gbcli_protocol::FontAsset;
use ldh_target::ObjectPriority;

use crate::art::Art;
use crate::memory::World;
use crate::model::Model;
use crate::oam::{Object, camera_px, table};
use crate::screen::Cell;

/// One frame: `width` × `height` shades, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Framebuffer {
    pub width: u16,
    pub height: u16,
    /// Each pixel's shade, 0 (white) to 3 (black), row-major.
    pub shades: Vec<u8>,
    /// The characters the screen shows that their font has no glyph for,
    /// or every one when no font was given: each drawn blank.
    pub missing_glyphs: Vec<char>,
}

impl Framebuffer {
    /// The shade at (`x`, `y`).
    pub fn shade(&self, x: u16, y: u16) -> u8 {
        self.shades[usize::from(y) * usize::from(self.width) + usize::from(x)]
    }
}

/// The frame the world shows now.
/// BGP's identity, each index its own shade.
pub(crate) const IDENTITY: u8 = 0xE4;

/// The BGP byte of the palette `bg.pal` last set, by `art` (gbcli's
/// answer), or the identity when none is set; None when `art` has no byte
/// for the one set.
pub(crate) fn bg_byte(model: &Model<'_>, world: &World<'_>, art: &Art) -> Option<u8> {
    match world.bg_pal {
        None => Some(IDENTITY),
        Some(a) => art
            .palettes
            .get(&model.typed.assets[a.index()].name)
            .copied(),
    }
}

/// `byte`'s every shade lightened by `shift` toward white, as the `dmg`
/// fade steps the shadows (05 ▸ Fades and flicker).
pub(crate) fn lightened(byte: u8, shift: u8) -> u8 {
    (0..4).fold(0, |out, i| {
        let s = ((byte >> (2 * i)) & 3).saturating_sub(shift);
        out | s << (2 * i)
    })
}

pub fn render(model: &Model<'_>, world: &World<'_>, art: &Art) -> Framebuffer {
    let p = model.profile();
    let (width, height) = (p.screen.width_px(), p.screen.height_px());
    let fixed = crate::screen::fixed_rows(model, world, p.screen.height_tiles);
    // Above a top hud's split the cartridge has OBJ off.
    let objects_from = crate::screen::top_hud_rows(model, world).saturating_mul(p.screen.tile_px);
    let font = font(model, art);
    let objects = table(model, world, art);
    let (cx, cy) = camera_px(&world.camera);
    let tile = p.screen.tile_px;
    let map_w = i32::from(p.maps.width_tiles * tile);
    let map_h = i32::from(p.maps.height_tiles * tile);
    let bgp = bg_byte(model, world, art).unwrap_or(IDENTITY);
    let mut shades = vec![0u8; usize::from(width) * usize::from(height)];
    let mut missing_glyphs = Vec::new();
    for line in 0..height {
        let l = usize::from(line);
        if world.bands.show.get(l).copied().flatten() == Some(false) {
            continue;
        }
        let row = &mut shades[l * usize::from(width)..(l + 1) * usize::from(width)];
        let on_fixed = fixed[usize::from(line / tile)];
        let sx = world
            .bands
            .scroll_x
            .get(l)
            .copied()
            .flatten()
            .map_or(cx, i32::from);
        let sy = world
            .bands
            .scroll_y
            .get(l)
            .copied()
            .flatten()
            .map_or(cy, i32::from);
        for (x, px) in (0..width).zip(row.iter_mut()) {
            let (map, mx, my) = if on_fixed {
                let r = crate::screen::fixed_map_row(model, world, line / tile).unwrap_or(0);
                (1, i32::from(x), i32::from(r * tile + line % tile))
            } else {
                (
                    0,
                    (sx + i32::from(x)).rem_euclid(map_w),
                    (sy + i32::from(line)).rem_euclid(map_h),
                )
            };
            let address = p.maps.cell_address(
                map,
                (mx / i32::from(tile)) as u16,
                (my / i32::from(tile)) as u16,
            );
            let (u, v) = ((mx % i32::from(tile)) as u8, (my % i32::from(tile)) as u8);
            *px = match world.screen.cell(address) {
                Some(Cell::Glyph(ch, f)) if !has_glyph(font_of(model, art, font, f), ch) => {
                    if !missing_glyphs.contains(&ch) {
                        missing_glyphs.push(ch);
                    }
                    0
                }
                Some(Cell::Owned(n)) => {
                    let ink = world.screen.owned(n)[usize::from(v)] & (0x80 >> u) != 0;
                    if ink { 3 } else { 0 }
                }
                Some(c) => cell_index(model, art, font, c, u, v),
                None => 0,
            };
            *px = (bgp >> (2 * *px)) & 3;
        }
        if line >= objects_from {
            draw_objects(&objects, p, i32::from(line), row);
        }
        for px in row.iter_mut() {
            *px = px.saturating_sub(world.screen.shift);
        }
    }
    for ch in world.screen.lacking() {
        if !missing_glyphs.contains(&ch) {
            missing_glyphs.push(ch);
        }
    }
    missing_glyphs.sort_unstable();
    Framebuffer {
        width,
        height,
        shades,
        missing_glyphs,
    }
}

/// Whether `font` draws `ch`; a space needs no glyph.
fn has_glyph(font: Option<&FontAsset>, ch: char) -> bool {
    let mut key = [0u8; 4];
    let key = ch.encode_utf8(&mut key);
    ch == ' ' || font.is_some_and(|f| f.glyphs.iter().any(|g| g.key == *key))
}

/// The objects line `line` shows, drawn over `row`.
fn draw_objects(objects: &[Object<'_>], p: &ldh_target::Profile, line: i32, row: &mut [u8]) {
    let mut shown: Vec<(usize, &Object<'_>)> = objects
        .iter()
        .enumerate()
        .filter(|(_, o)| (o.y..o.y + o.height).contains(&line))
        .take(usize::from(p.oam.per_line))
        .collect();
    if p.oam.priority == ObjectPriority::LeftmostThenTable {
        shown.sort_by_key(|&(i, o)| (o.x, i));
    }
    let w = i32::from(p.oam.object_width);
    for (x, px) in row.iter_mut().enumerate() {
        if let Some(c) = shown
            .iter()
            .map(|(_, o)| o.pixel(w, x as i32, line))
            .find(|&c| c != 0)
        {
            *px = c;
        }
    }
}

/// The color index of pixel (`u`, `v`) of what a cell shows.
fn cell_index(model: &Model<'_>, art: &Art, font: Option<&FontAsset>, c: Cell, u: u8, v: u8) -> u8 {
    match c {
        Cell::Glyph(ch, f) => {
            let mut key = [0u8; 4];
            let key = ch.encode_utf8(&mut key);
            let ink = font_of(model, art, font, f)
                .and_then(|f| f.glyphs.iter().find(|g| g.key == *key))
                .is_some_and(|g| g.rows[usize::from(v)] & (0x80 >> u) != 0);
            if ink { 3 } else { 0 }
        }
        Cell::Tile {
            tiles,
            kind,
            cell16,
            col,
            row,
        } => {
            let Some(image) = art.images.get(&model.typed.assets[tiles.index()].name) else {
                return 0;
            };
            let kind = u32::from(kind);
            let (tx, ty) = if cell16 {
                let per_row = (image.asset.width / 2).max(1);
                (
                    2 * (kind % per_row) + u32::from(col),
                    2 * (kind / per_row) + u32::from(row),
                )
            } else {
                let per_row = image.asset.width.max(1);
                (kind % per_row, kind / per_row)
            };
            image
                .tile_at(tx, ty)
                .map_or(0, |e| image.pixel(e.index, u, v))
        }
        // Drawn from the screen's owned tiles (render).
        Cell::Owned(_) => 0,
        // Not built: the screen keeps no canvas pixels (canvas.rs), so a
        // canvas is drawn blank, shade 0, in every frame and `--shot`
        // (review rv263 F7; `ldh run --help` and `ldh help std draw` say
        // so). `ink_at` reads the pixels the run keeps.
        Cell::Canvas { .. } => 0,
        // A picture's image is its tile map, one entry a tile.
        Cell::Picture { picture, col, row } => art
            .images
            .get(&model.typed.assets[picture.index()].name)
            .and_then(|image| {
                let e = image.tile_at(u32::from(col), u32::from(row))?;
                Some(image.pixel(e.index, u, v))
            })
            .unwrap_or(0),
    }
}

/// The font a glyph kept with font `f` draws in: the declared font `f`
/// names, else the game font `game`.
fn font_of<'g>(
    model: &Model<'_>,
    art: &'g Art,
    game: Option<&'g FontAsset>,
    f: Option<ldh_ir::ast::AssetId>,
) -> Option<&'g FontAsset> {
    match f {
        Some(f) => art.fonts.get(&model.typed.assets[f.index()].name),
        None => game,
    }
}

/// The game font: the game's `font:`, else the one the art holds when it
/// holds one (ldh-std ships no built-in font yet).
fn font<'g>(model: &Model<'_>, art: &'g Art) -> Option<&'g FontAsset> {
    match model.typed.game.as_ref().and_then(|g| g.font) {
        Some(f) => art.fonts.get(&model.typed.assets[f.index()].name),
        None if art.fonts.len() == 1 => art.fonts.values().next(),
        None => None,
    }
}
