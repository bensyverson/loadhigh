//! Canvases on the cartridge (04 §7 ▸ Canvases; 06 ▸ Memory layout ▸
//! Canvases): each canvas as the lowering placed it, its buffer laid out
//! as [`crate::canvas`] lays it for both executors, and what a canvas
//! built-in does as an op ([`CanvasDraw`], [`CanvasRead`]). A canvas value
//! at run time is its index in [`super::Program::canvases`], in
//! declaration order.

use serde::{Deserialize, Serialize};

/// One canvas as lowered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Canvas {
    /// The declaration's name.
    pub name: String,
    /// Its size in tiles.
    pub cols: u8,
    pub rows: u8,
    /// Its buffer's address: 16 bytes a tile, tiles column by column.
    pub buffer: u16,
    /// Its dirty bits' address, tile `t` bit `t % 8` of byte `t / 8`, then
    /// the trickle's two-byte cursor, the tile it looks at first.
    pub dirty: u16,
    /// The video-memory tile number of its tile 0; its tiles follow.
    pub first_tile: u16,
    pub saved: bool,
    /// The scene (an index of [`super::Program::scenes`]) whose state it
    /// is, reset to ink 0 at each of its starts; None for program state.
    pub scene: Option<usize>,
    /// The scenes that name it, which trickle it and mark it dirty at
    /// their starts.
    pub named_by: Vec<usize>,
}

impl Canvas {
    /// Its tiles.
    pub fn tiles(&self) -> u16 {
        u16::from(self.cols) * u16::from(self.rows)
    }

    /// Its buffer's bytes.
    pub fn bytes(&self) -> u16 {
        self.tiles() * 16
    }

    /// Its dirty bits' bytes.
    pub fn dirty_bytes(&self) -> u16 {
        self.tiles().div_ceil(8)
    }

    /// The address of the trickle's cursor, after the dirty bits.
    pub fn cursor(&self) -> u16 {
        self.dirty + self.dirty_bytes()
    }
}

/// What a drawing built-in does, its arguments after the canvas in
/// parameter order: `plot(x, y, ink)`, `hline(x0, x1, y, ink)`,
/// `vline(x, y0, y1, ink)`, `fill(ink)`, each a `u8`, and
/// `stamp(sprite, frame, x, y)`, whose sprite is the index of the sprite
/// among the program's sprites in the typed AST's order (by name), a constant
/// ([`super::Program::stamps`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasDraw {
    Plot,
    Hline,
    Vline,
    Fill,
    Stamp,
}

/// What a reading built-in or field gives, its arguments after the canvas:
/// `ink_at(x, y)` and `extent(x, y, step)` (`step` an `i8`), a `u8`;
/// `width` and `height`, a `u8`; `pending`, a `bool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasRead {
    InkAt,
    Extent,
    Width,
    Height,
    Pending,
}

impl CanvasDraw {
    /// How many arguments follow the canvas.
    pub fn arity(self) -> usize {
        match self {
            CanvasDraw::Plot => 3,
            CanvasDraw::Hline | CanvasDraw::Vline | CanvasDraw::Stamp => 4,
            CanvasDraw::Fill => 1,
        }
    }
}

impl CanvasRead {
    /// How many arguments follow the canvas.
    pub fn arity(self) -> usize {
        match self {
            CanvasRead::InkAt => 2,
            CanvasRead::Extent => 3,
            CanvasRead::Width | CanvasRead::Height | CanvasRead::Pending => 0,
        }
    }
}
