//! Pictures on the cartridge (04 §7 ▸ `blit`; 09 ▸ The pipeline): the art
//! a host converted, as the lowering takes it ([`PictureArt`]), and what
//! the lowering made of it ([`Picture`]): its tiles placed in video memory
//! and each cell's tile number there, which a `blit` queues a row at a
//! time.

use serde::{Deserialize, Serialize};

/// One `picture` declaration's converted art, in the converter's terms but
/// no type of its own: the host makes it from gbcli's answer, so the
/// lowering stays free of gbcli's types.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureArt {
    /// The declaration's name.
    pub name: String,
    /// The picture's distinct tiles, 16 bytes an 8x8 tile, as the
    /// conversion kept them.
    pub tiles: Vec<u8>,
    /// Each cell's tile in `tiles`, rows top to bottom and each row left
    /// to right, the picture's width a row; None for a cell past the
    /// image, which shows the blank tile, as the interpreter draws it.
    pub cells: Vec<Option<u16>>,
}

/// One picture as lowered: its size in tiles, where its tiles are in video
/// memory and each cell's tile number. A picture whose art the host did
/// not give shows the blank tile in every cell, as the interpreter draws a
/// picture it holds no art for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// The declaration's name.
    pub name: String,
    /// Its size in tiles, each at most the hardware map's side.
    pub width: u8,
    pub height: u8,
    /// The video-memory tile number of its first tile, in the block
    /// objects and the background share (`$8000`); its tiles follow.
    pub first_tile: u16,
    /// Its tiles' data, 16 bytes a tile; empty when no art was given.
    pub tiles: Vec<u8>,
    /// Each cell's tile number in video memory, `width` a row.
    pub cells: Vec<u8>,
}
