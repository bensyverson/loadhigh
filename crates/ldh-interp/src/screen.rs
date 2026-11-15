//! What the screen shows, as far as a test's `shown(t)` reads it (07 ▸
//! `ldh test`; question 132): the glyph each cell of the two hardware maps
//! holds, landed when the visible lane applies the write that put it there
//! (queue.rs), and the shifts of an `await fade` (question 496). On the ROM
//! the same question is a read of the map's tile numbers at the text's
//! cells (spike S1 lowering ▸ `shown(s)`, G12).
//!
//! A cell written by anything but text (a `settile`, a map draw) holds no
//! glyph; one never written holds none either. Writes outside the maps
//! (tile data) change no cell, so a glyph is its character whatever the
//! tile data shows.

use std::collections::HashMap;

use ldh_ir::ast::{AssetData, Edge, SceneSetting};

use crate::memory::World;
use crate::model::Model;

/// The cells' glyphs by their VRAM address, and the fade.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    glyphs: HashMap<u16, char>,
    /// The palette shifts an `await fade` has left, 0 to 3; at 3 the
    /// screen is blank.
    pub shift: u8,
}

impl Screen {
    /// One queue entry landing: `length` bytes from `address`, each the
    /// glyph `glyphs` gives it, or none for a write of tiles.
    pub fn land(&mut self, address: u16, length: u16, glyphs: Option<&[char]>) {
        for i in 0..length {
            let a = address.wrapping_add(i);
            match glyphs.and_then(|g| g.get(usize::from(i))) {
                Some(&c) => {
                    self.glyphs.insert(a, c);
                }
                None => {
                    self.glyphs.remove(&a);
                }
            }
        }
    }

    fn at(&self, address: Option<u16>) -> Option<char> {
        address.and_then(|a| self.glyphs.get(&a).copied())
    }
}

/// A scene start's map draw behind its implicit cut, which lands at once
/// (04 §7 ▸ Scene start): the scene's map over the first hardware map
/// from its top left, clipped to the hardware's, or the whole map blank
/// for a scene with none (as view.rs ▸ seamless_draw draws it). Whatever
/// the old scene still had queued lands first.
pub fn cut_draw(model: &Model<'_>, world: &mut World<'_>) {
    let maps = model.profile().maps;
    let (cols, rows) = match world.scene_map.map(|a| &model.typed.assets[a.index()].data) {
        Some(AssetData::Map(m)) => {
            let tiles = usize::from(m.cell / 8).max(1);
            let cols = m.rows.first().map_or(0, Vec::len) * tiles;
            (cols, m.rows.len() * tiles)
        }
        _ => (
            usize::from(maps.width_tiles),
            usize::from(maps.height_tiles),
        ),
    };
    world.queue.flush(&mut world.screen);
    let cols = cols.min(usize::from(maps.width_tiles)) as u16;
    let rows = rows.min(usize::from(maps.height_tiles)) as u16;
    for r in 0..rows {
        if let Some(a) = maps.cell_address(0, 0, r) {
            world.screen.land(a, cols, None);
        }
    }
}

/// `shown(t)`: whether `t`'s glyphs stand in consecutive cells of one row
/// of the screen, as the visible lane has landed them, and the screen is
/// not faded blank. A row of the screen shows the fixed layer where a
/// `hud` or the `messages` box covers it, and else the background at the
/// camera, wrapping at the hardware map's edges (question 132's reading).
pub fn shown(model: &Model<'_>, world: &World<'_>, t: &[char]) -> bool {
    if world.screen.shift >= 3 {
        return false;
    }
    let p = model.profile();
    let (w, h) = (p.screen.width_tiles, p.screen.height_tiles);
    let fixed = fixed_rows(model, world, h);
    let (cx, cy) = camera_tiles(world, p.screen.tile_px);
    (0..h).any(|row| {
        let cells: Vec<Option<char>> = (0..w)
            .map(|col| {
                let a = if fixed[usize::from(row)] {
                    p.maps.cell_address(1, col, row)
                } else {
                    let c = (cx + col) % p.maps.width_tiles;
                    let r = (cy + row) % p.maps.height_tiles;
                    p.maps.cell_address(0, c, r)
                };
                world.screen.at(a)
            })
            .collect();
        holds(&cells, t)
    })
}

/// Whether `t` is a run of `cells`; an empty `t` is in any row.
fn holds(cells: &[Option<char>], t: &[char]) -> bool {
    t.is_empty()
        || cells
            .windows(t.len())
            .any(|w| w.iter().zip(t).all(|(c, g)| *c == Some(*g)))
}

/// Which screen rows the fixed layer covers: a top `hud`'s first rows, a
/// bottom one's last, and the `messages` box's.
fn fixed_rows(model: &Model<'_>, world: &World<'_>, h: u16) -> Vec<bool> {
    let mut fixed = vec![false; usize::from(h)];
    let mut cover = |from: u16, n: u16| {
        for r in from..from.saturating_add(n).min(h) {
            fixed[usize::from(r)] = true;
        }
    };
    for s in &model.typed.scenes[world.scene_index].settings {
        match *s {
            SceneSetting::Hud {
                edge: Edge::Top,
                rows,
            } => cover(0, u16::from(rows)),
            SceneSetting::Hud {
                edge: Edge::Bottom,
                rows,
            } => cover(h.saturating_sub(u16::from(rows)), u16::from(rows)),
            SceneSetting::Messages { rows, at_row, .. } => {
                cover(u16::from(at_row), u16::from(rows));
            }
            _ => {}
        }
    }
    fixed
}

/// The camera's top-left map cell, in whole tiles.
fn camera_tiles(world: &World<'_>, tile_px: u16) -> (u16, u16) {
    let tile = |v: &ldh_tables::Value| {
        // A `px` value's raw form has 8 fraction bits (view.rs).
        let px = v.raw() >> 8;
        u16::try_from(px / i64::from(tile_px)).unwrap_or(0)
    };
    match &world.camera {
        crate::value::Val::Vec2(x, y) => (tile(x), tile(y)),
        _ => (0, 0),
    }
}
