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
    /// The background id its tile kind 0 shows; kind `k` shows id
    /// `first_tile + k`, past the font's glyphs (id 0 stays blank).
    pub first_tile: u8,
    /// An `edits N` map's log; None for a map with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<EditLog>,
    /// Hardware tiles a cell is on a side: 1 for a `cell 8` map, 2 for a
    /// `cell 16` one (as [`SceneMap::tiles`], whichever scene shows it).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub tiles: u8,
    /// Its `bank NAME` option: in a banked game the plan keeps the maps
    /// naming one bank in one ROM bank (06 ▸ Banking; question 753 (a)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank: Option<String>,
}

/// An `edits N` map's log (04 §7 ▸ Logic-readable maps; 05 ▸ Camera and
/// streaming, Revision 563 (c)): in WRAM outside every scene's memory,
/// since it outlives its scene, a count byte and then `capacity` entries
/// of three bytes each, the cell's column, its row and the kind it holds,
/// in the order the cells were first logged. A read of the map is its
/// ROM cell patched by the log; `clear_edits` empties it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditLog {
    /// The count byte's address; the entries follow it.
    pub at: u16,
    /// N, the cells the log holds.
    pub capacity: u8,
}

impl EditLog {
    /// The log's bytes: the count, then three per entry.
    pub fn bytes(capacity: u8) -> u16 {
        1 + 3 * u16::from(capacity)
    }
}

/// A scene's `map` setting (04 §7 ▸ Scene start): the map it shows,
/// one of `options`, chosen at the scene's start by `pick`'s value (a
/// `var` or a constant: `map LEVELS[level_no]`, patterns.md Errata 36),
/// or the one option when `pick` is None.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownMap {
    /// The index of the option shown, read at the scene's start; the
    /// chosen handle is then kept in `wMapShown`, which a read of the
    /// scene's map (`map`, `Level.map`) loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Operand>,
    pub options: Vec<SceneMap>,
}

/// One map a scene's `map` setting can show: at the scene's start the
/// shadow is loaded from ROM and the legend spawns made; the picture
/// lands on the first hardware map, unqueued, with the display off,
/// before the scene's first tick (04 §7 ▸ Scene start).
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
    /// Hardware tiles a cell is on a side: 1 for a `cell 8` map, 2 for a
    /// `cell 16` one, whose cell of kind `k` shows tiles `first_tile + 4k`
    /// to `+ 3`, left to right, then top to bottom (patterns.md Errata 36).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub tiles: u8,
    /// For a map larger than the screen, its legend spawns as spawn points,
    /// one per entry of [`SceneMap::spawns`], each made as its cell enters
    /// the activation band rather than all at the scene's start; None for
    /// a map no larger than the screen, whose spawns the start makes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
}

/// A map larger than the screen's spawn points (05 ▸ Spawn points in
/// maps, Revisions 565 and 568; leaf wahleh): each armed, live or spent,
/// its state 3 bytes in the program word `wPoints` after its header
/// ([`Points::HEADER`]): its actor's slot, high byte 0 while armed and
/// $FF once spent, then the slot's generation it saw. Every figure is
/// ldh-target's stream.rs's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Points {
    /// The axes the map scrolls on (is larger than the screen along), x
    /// then y: the band and the despawn line lie on these alone.
    pub scrolls: [bool; 2],
    /// Each legend spawn's point, in legend order.
    pub points: Vec<Point>,
}

impl Points {
    /// `wPoints`' header bytes: the shown table's address (0 for none),
    /// the camera the band was last taken at (x, then y, each a `u16` of
    /// whole pixels), and scratch.
    pub const HEADER: u16 = 16;

    /// `wPoints`' bytes for `points` points at most in a map.
    pub fn bytes(points: usize) -> u16 {
        Self::HEADER + 3 * points as u16
    }
}

/// One spawn point's figures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    /// The camera positions, whole pixels, with which its cell lies in the
    /// band, on x then y: from the first to before the second; 0 to
    /// `u16::MAX` on an axis the map does not scroll on.
    pub band: [[u16; 2]; 2],
    /// Whether its cell lies in the band with the camera at the scene's
    /// start, (0, 0), so the start makes it.
    pub at_start: bool,
    /// The offsets in its actor's slot of `pos`'s x and y, each a `px`.
    pub pos: [u16; 2],
    /// The despawn line on x, then y, for its kind's size: its actor is
    /// despawned on an axis the map scrolls on with `pos`'s whole pixels
    /// at or below camera − the first, or at or past camera + the second.
    pub despawn: [[u16; 2]; 2],
}

fn one() -> u8 {
    1
}

fn is_one(n: &u8) -> bool {
    *n == 1
}

/// One legend spawn (05 ▸ Spawn points in maps): a slot of `group` taken
/// as a spawn statement takes one, live at once, then each constant
/// argument stored at its offset in the slot (`pos` first).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LegendSpawn {
    pub group: usize,
    pub args: Vec<(u16, Operand)>,
}
