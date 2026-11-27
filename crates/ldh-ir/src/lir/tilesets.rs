//! Tilesets on the ROM (04 §7 ▸ Scene start; 09 ▸ Shared types across the
//! seam): the art a host converted for a map's tileset ([`TilesetArt`])
//! and the run of video-memory tiles the lowering made of it
//! ([`TileRun`]), loaded with the display off at power-on at the tile the
//! map's `first_tile` names, so a cell of kind `k` shows the pixels the
//! interpreter draws.

use serde::{Deserialize, Serialize};

/// One `tiles` declaration's converted art, in the converter's terms but
/// no type of its own: the host makes it from gbcli's answer, so the
/// lowering stays free of gbcli's types.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilesetArt {
    /// The declaration's name.
    pub name: String,
    /// The hardware tiles a kind is on a side, 1 for a tileset its maps
    /// draw as `cell 8` and 2 for `cell 16`.
    pub side: u8,
    /// Each kind's tiles in kind order, `side` x `side` of them to a
    /// kind, left to right then top to bottom, 16 bytes a tile, a tile
    /// the strip does not hold blank (as the interpreter draws it).
    pub tiles: Vec<u8>,
}

/// A tileset's tiles as the ROM loads them: kind 0's first tile at tile
/// number `first`, the rest in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRun {
    /// The tileset's declared name.
    pub tileset: String,
    pub first: u8,
    /// 16 bytes a tile.
    pub tiles: Vec<u8>,
}

/// One `tiles` declaration's strip as its file draws it, in pixels: what
/// D-TILES-STRIP-SIZE judges against the maps' cell size (the checker's
/// own function of this and the typed program, since only a host reads a
/// file). Read from the PNG's header, so no conversion is needed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripSize {
    /// The declaration's name.
    pub name: String,
    /// The file as the game names it, relative to the game's folder.
    pub file: String,
    pub width: u32,
    pub height: u32,
}

/// Where one tileset's tiles lie when the program's tilesets are scoped to
/// scenes (04 §7 ▸ Tile data under `seamless`; [`crate::tile_slots`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotSet {
    /// The tileset's declared name.
    pub tileset: String,
    /// The background id of its first tile; kind `k` of a `cell 8`
    /// tileset is at `first + k`.
    pub first: u8,
    /// Its tiles, all of which a load or a stream moves.
    pub tiles: u16,
    /// Its art in [`super::Program::tile_runs`]; None where the host gave
    /// none, whose tiles are loaded and streamed blank.
    pub run: Option<usize>,
}

/// The tilesets scoped to scenes: a game whose tilesets total more than
/// the background's ids hold. No tileset is loaded at power-on; a scene
/// start through a cut loads the scene's, with the display off, and a
/// seamless one streams those the old scene does not hold through the
/// write queue ([`crate::tile_slots::TileSlots::stream_sets`]). None for
/// a game whose tilesets are all resident.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileScopes {
    pub sets: Vec<SlotSet>,
    /// By scene (an index of [`super::Program::scenes`]), the indices of
    /// `sets` it holds.
    pub scenes: Vec<Vec<usize>>,
}
