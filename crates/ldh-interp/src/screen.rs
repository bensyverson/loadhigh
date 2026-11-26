//! What the screen shows, as far as a test's `shown(t)` reads it (07 ▸
//! `ldh test`; question 132): the glyph each cell of the two hardware maps
//! holds, landed when the visible lane applies the write that put it there
//! (queue.rs), and the shifts of an `await fade` (question 496). On the ROM
//! the same question is a read of the map's tile numbers at the text's
//! cells (spike S1 lowering ▸ `shown(s)`, G12).
//!
//! Each cell also keeps what it shows, for the framebuffer (frame.rs): a
//! glyph, or a tile of a tileset's kind. A cell written by anything but
//! text holds no glyph; one never written holds nothing. Writes outside
//! the maps (tile data) change no cell, so a glyph is its character
//! whatever the tile data shows.

use std::collections::HashMap;

use ldh_ir::ast::{AssetData, AssetId, Edge, MapData, SceneSetting};

use crate::memory::World;
use crate::model::Model;

/// What one hardware map cell shows, as the write that landed there left
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// A text's glyph and the font it is drawn in: None for the game
    /// font, else a declared fixed font other than it (04 §7 ▸ Fonts in
    /// text), so the framebuffer draws it from that font and the ROM side
    /// reads it by that font's numbering.
    Glyph(char, Option<AssetId>),
    /// One tile of kind `kind` of tileset `tiles`: a `cell 16` kind's
    /// tile (`col`, `row`) of its two by two, (0, 0) for a `cell 8` one.
    Tile {
        tiles: AssetId,
        kind: u16,
        cell16: bool,
        col: u8,
        row: u8,
    },
    /// Tile (`col`, `row`) of picture `picture`, which `blit` wrote.
    Picture {
        picture: AssetId,
        col: u16,
        row: u16,
    },
    /// Tile `tile` of canvas `canvas`, by the canvas's own column-by-column
    /// numbering, which `blit` wrote (canvas.rs). The screen keeps no
    /// canvas pixels, so the framebuffer draws it blank.
    Canvas { canvas: AssetId, tile: u16 },
    /// Owned tile `n` of a text in a variable font, its pixels the ones
    /// [`Screen::owned`] holds for it (vartype.rs): the message box's row
    /// r, column c is owned tile 20r + c (09 ▸ Fonts ▸ Where glyphs live).
    Owned(u16),
}

/// The cells by their VRAM address, and the fade.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    cells: HashMap<u16, Cell>,
    /// Each owned tile's pixels as the drains have landed them, 1bpp, row
    /// 0 first, bit 7 the leftmost, a set bit ink; one never written is
    /// blank.
    owned: HashMap<u16, [u8; 8]>,
    /// The characters a variable font lacked when a text was typed in it:
    /// owned tiles hold no characters, so the frame reports these as it
    /// does a fixed font's missing glyphs (vartype.rs).
    lacking: std::collections::BTreeSet<char>,
    /// The frame each animated base kind's tile data holds, as the
    /// drains have landed them (animtiles.rs): a base never written holds
    /// its own pixels, which is frame 0.
    frames: HashMap<(AssetId, u16), u16>,
    /// The palette shifts an `await fade` has left, 0 to 3; at 3 the
    /// screen is blank.
    pub shift: u8,
}

impl Screen {
    /// One queue entry landing: `length` bytes from `address`, each the
    /// cell `cells` gives it, or nothing known for a write without them.
    pub fn land(&mut self, address: u16, length: u16, cells: Option<&[Cell]>) {
        for i in 0..length {
            let a = address.wrapping_add(i);
            match cells.and_then(|g| g.get(usize::from(i))) {
                Some(&c) => {
                    self.cells.insert(a, c);
                }
                None => {
                    self.cells.remove(&a);
                }
            }
        }
    }

    /// A tile animation's step landing: base `f.base`'s tile data now
    /// holds frame `f.frame`'s pixels.
    pub fn land_frame(&mut self, f: ldh_ir::animtiles::FrameWrite) {
        self.frames.insert((f.tileset, f.base), f.frame);
    }

    /// The kind whose pixels the tile data of kind `kind` of `tileset`
    /// holds: the frame a step landed in it, else the kind itself.
    pub fn shown_kind(&self, tileset: AssetId, kind: u16) -> u16 {
        self.frames.get(&(tileset, kind)).copied().unwrap_or(kind)
    }

    /// `cell` as it is drawn: a tile of an animated base takes the pixels
    /// of the frame its tile data holds. What a cell names (the map's
    /// byte) is unchanged, so only a drawing reads this.
    pub fn drawn(&self, cell: Cell) -> Cell {
        match cell {
            Cell::Tile {
                tiles,
                kind,
                cell16,
                col,
                row,
            } => Cell::Tile {
                tiles,
                kind: self.shown_kind(tiles, kind),
                cell16,
                col,
                row,
            },
            other => other,
        }
    }

    /// Owned tile `n`'s pixels landing (vartype.rs).
    pub fn land_owned(&mut self, n: u16, rows: [u8; 8]) {
        self.owned.insert(n, rows);
    }

    /// A text typed in a variable font that lacks `c`.
    pub fn note_lacking(&mut self, c: char) {
        self.lacking.insert(c);
    }

    /// The characters variable fonts lacked, in order.
    pub fn lacking(&self) -> impl Iterator<Item = char> + '_ {
        self.lacking.iter().copied()
    }

    /// Owned tile `n`'s pixels as they have landed; blank when never
    /// written.
    pub fn owned(&self, n: u16) -> [u8; 8] {
        self.owned.get(&n).copied().unwrap_or_default()
    }

    fn at(&self, address: Option<u16>) -> Option<char> {
        match self.cell(address) {
            Some(Cell::Glyph(c, _)) => Some(c),
            _ => None,
        }
    }

    /// What the cell at `address` shows; None for one never written.
    pub fn cell(&self, address: Option<u16>) -> Option<Cell> {
        address.and_then(|a| self.cells.get(&a).copied())
    }
}

/// Tile row `r` of map `m`'s cells, `grid` its cells as they stand: one
/// [`Cell::Tile`] a hardware cell, a `cell 16` map cell two of them.
pub fn map_row(m: &MapData, grid: &[Vec<Option<u16>>], r: usize) -> Vec<Cell> {
    let tiles = usize::from(m.cell / 8).max(1);
    let Some(cells) = grid.get(r / tiles) else {
        return Vec::new();
    };
    cells
        .iter()
        .flat_map(|k| (0..tiles).map(move |c| (k, c)))
        .map(|(k, c)| Cell::Tile {
            tiles: m.tileset,
            // No checked program has a cell without a kind (MapData).
            kind: k.unwrap_or(0),
            cell16: tiles == 2,
            col: c as u8,
            row: (r % tiles) as u8,
        })
        .collect()
}

/// A scene start's map draw behind its implicit cut, which lands at once
/// (04 §7 ▸ Scene start): the scene's map over the first hardware map
/// from its top left, clipped to the hardware's. A scene with none draws
/// nothing: the screen is not cleared, so it shows what the last scene
/// left (04 §3 ▸ Lifecycle, rulings ▸ Eleventh round 2), but for the
/// window map's rows the new scene's fixed layer shows, which are blanked
/// (question 917 (a)). Whatever the old scene still had queued lands
/// first.
pub fn cut_draw(model: &Model<'_>, world: &mut World<'_>) {
    let maps = model.profile().maps;
    let map = world
        .scene_map
        .and_then(|a| match &model.typed.assets[a.index()].data {
            AssetData::Map(m) => Some((a, m)),
            _ => None,
        });
    let (cols, rows) = match map {
        Some((_, m)) => {
            let tiles = usize::from(m.cell / 8).max(1);
            let cols = m.rows.first().map_or(0, Vec::len) * tiles;
            (cols, m.rows.len() * tiles)
        }
        None => (0, 0),
    };
    world.queue.flush(&mut world.screen);
    let layer = ldh_ir::ast::fixed_layer(&model.typed.scenes[world.scene_index].settings);
    let shown = layer.rows(&model.profile().screen).len() as u16;
    for r in 0..shown.min(maps.height_tiles) {
        if let Some(a) = maps.cell_address(1, 0, r) {
            world
                .screen
                .land(a, model.profile().screen.width_tiles, None);
        }
    }
    let cols = cols.min(usize::from(maps.width_tiles)) as u16;
    let rows = rows.min(usize::from(maps.height_tiles)) as u16;
    for r in 0..rows {
        let cells = map.map(|(a, m)| map_row(m, world.grid(a, m), usize::from(r)));
        if let Some(a) = maps.cell_address(0, 0, r) {
            world.screen.land(a, cols, cells.as_deref());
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
    visible_rows(model, world).iter().any(|(_, row)| {
        let cells: Vec<Option<char>> = row.iter().map(|&a| world.screen.at(a)).collect();
        holds(&cells, t)
    })
}

/// Each screen row, top to bottom: whether the fixed layer covers it, and
/// the hardware map cell each of its columns shows, as [`shown`] reads
/// them (None past the hardware maps).
pub fn visible_rows(model: &Model<'_>, world: &World<'_>) -> Vec<(bool, Vec<Option<u16>>)> {
    let p = model.profile();
    let (w, h) = (p.screen.width_tiles, p.screen.height_tiles);
    let fixed = fixed_rows(model, world, h);
    let (cx, cy) = camera_tiles(world, p.screen.tile_px);
    (0..h)
        .map(|row| {
            let f = fixed[usize::from(row)];
            let cells = (0..w)
                .map(|col| {
                    if f {
                        fixed_map_row(model, world, row)
                            .and_then(|r| p.maps.cell_address(1, col, r))
                    } else {
                        let c = (cx + col) % p.maps.width_tiles;
                        let r = (cy + row) % p.maps.height_tiles;
                        p.maps.cell_address(0, c, r)
                    }
                })
                .collect();
            (f, cells)
        })
        .collect()
}

/// Whether `t` is a run of `cells`; an empty `t` is in any row.
fn holds(cells: &[Option<char>], t: &[char]) -> bool {
    t.is_empty()
        || cells
            .windows(t.len())
            .any(|w| w.iter().zip(t).all(|(c, g)| *c == Some(*g)))
}

/// The window map's row that screen row `row` of the running scene's
/// fixed layer shows: how many of its rows are above it, as the
/// cartridge's window counts its lines (ldh-ir's `lir::window_row`;
/// patterns.md Errata 229; question 917 (a)); None where the fixed layer
/// does not cover the row.
pub fn fixed_map_row(model: &Model<'_>, world: &World<'_>, row: u16) -> Option<u16> {
    let p = model.profile();
    let layer = ldh_ir::ast::fixed_layer(&model.typed.scenes[world.scene_index].settings);
    let mask = layer
        .rows(&p.screen)
        .into_iter()
        .filter(|&r| r < 32)
        .fold(0u32, |m, r| m | 1 << r);
    ldh_ir::lir::window_row(mask, row)
}

/// Which screen rows the fixed layer covers: a top `hud`'s first rows and
/// its overlay's (question 570), a bottom one's last, and the `messages`
/// box's, as ldh-target's `FixedLayer::rows` gives them from the scene's
/// settings.
pub fn fixed_rows(model: &Model<'_>, world: &World<'_>, h: u16) -> Vec<bool> {
    let p = model.profile();
    let layer = ldh_ir::ast::fixed_layer(&model.typed.scenes[world.scene_index].settings);
    let mut fixed = vec![false; usize::from(h)];
    for r in layer.rows(&p.screen) {
        if let Some(f) = fixed.get_mut(usize::from(r)) {
            *f = true;
        }
    }
    fixed
}

/// How many screen rows a top `hud` takes, 0 without one: the rows above
/// the first split, where the cartridge keeps objects off so they never
/// draw over the HUD (05 ▸ HUD; 06 ▸ Window and sprites at a split). A
/// bottom `hud` and the `messages` box turn nothing off: a second window
/// segment's entry writes only WX, and below a top HUD's split OBJ is on.
pub fn top_hud_rows(model: &Model<'_>, world: &World<'_>) -> u16 {
    model.typed.scenes[world.scene_index]
        .settings
        .iter()
        .find_map(|s| match *s {
            SceneSetting::Hud {
                edge: Edge::Top,
                rows,
                ..
            } => Some(u16::from(rows)),
            _ => None,
        })
        .unwrap_or(0)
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
