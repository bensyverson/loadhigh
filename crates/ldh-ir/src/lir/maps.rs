//! Maps (05 ▸ std.platformer ▸ The one map read; 04 §7 ▸ Scene start;
//! patterns.md Errata 20): each map's cells and flag bytes as logic reads
//! them, and what a scene's `map` setting does at the scene's start.

use serde::{Deserialize, Serialize};

use super::Operand;

/// A map's cells as logic reads them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map {
    pub name: String,
    /// Columns and rows of cells.
    pub width: u8,
    pub height: u8,
    /// Each cell's tile kind, row by row from the top: the ROM's copy.
    pub cells: Vec<u8>,
    /// Each tile kind's flag byte, bit `i` set when the kind has the
    /// program's tile property `i` (the typed AST's `tile_props` order).
    pub props: Vec<u8>,
    /// The flag byte of a column off the map: `solid`'s bit (05).
    pub off_column: u8,
    /// A `ram` map's shadow (its current cells, row by row, on a page of
    /// its scene's arm of the union, 06 ▸ Memory layout), which logic
    /// reads in place of [`Map::cells`]; None for a map read from ROM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<u16>,
    /// The tile its tile kind 0 shows; kind `k` shows tile `first_tile +
    /// k`, past the font's glyphs (tile 0 stays blank).
    pub first_tile: u8,
}

/// A scene's `map` setting: at the scene's start the shadow is loaded
/// from ROM and the legend spawns made; the picture lands on the first
/// hardware map, unqueued, with the display off, before the scene's
/// first tick (04 §7 ▸ Scene start).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneMap {
    /// The map's handle ([`super::Program::maps`]).
    pub map: u8,
    /// The picture: the hardware map cell its top-left cell lands on, the
    /// hardware map's row stride, and the columns and rows it shows (the
    /// map's, clipped to the hardware map's).
    pub at: u16,
    pub stride: u16,
    pub cols: u8,
    pub rows: u8,
    /// The legend's spawns in reading order.
    pub spawns: Vec<LegendSpawn>,
}

/// One legend spawn (05 ▸ Spawn points in maps): a slot of `group` taken
/// as a spawn statement takes one, live at once, then each constant
/// argument stored at its offset in the slot (`pos` first).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LegendSpawn {
    pub group: usize,
    pub args: Vec<(u16, Operand)>,
}
