//! Background tile animation on the cartridge (04 §7 ▸ Background tile
//! animation; 06 ▸ Memory layout ▸ Tile animation): each scene's
//! declarations as the lowering placed them, the schedule the shared
//! [`crate::animtiles`] gives. The cartridge keeps, per declaration, the
//! ticks to its next step and the frame it shows, and queues each step's
//! base tile data from ROM.

use serde::{Deserialize, Serialize};

/// Where one frame's pixels are in ROM: a tileset's run
/// ([`super::TileRun`]) at a byte offset, or, for a tileset the host gave
/// no art, a blank kept for the purpose (the interpreter draws every tile
/// of an artless strip blank).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimSource {
    /// `offset` bytes into [`super::Program::tile_runs`]`[run]`.
    Run {
        run: usize,
        offset: u16,
    },
    Blank,
}

/// One base: the tile data it rewrites and each frame's pixels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimBase {
    /// The video-memory address of its first tile.
    pub dest: u16,
    /// The bytes a step writes: 16 for a `cell 8` kind, 64 for `cell 16`.
    pub bytes: u8,
    /// Frame `i`'s pixels, a list's first the base's own.
    pub frames: Vec<AnimSource>,
}

/// One `animtiles` declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimDecl {
    /// `every N`.
    pub every: u8,
    /// The ticks from a scene's tick 0 to its first step: `every` less
    /// the offset.
    pub first: u8,
    pub bases: Vec<AnimBase>,
}

impl AnimDecl {
    /// The frames of each base.
    pub fn frames(&self) -> usize {
        self.bases.first().map_or(0, |b| b.frames.len())
    }
}

/// The declarations a scene runs: those of its map's tileset, in source
/// order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimSet {
    pub decls: Vec<AnimDecl>,
}

/// The program's tile animation: each distinct set of declarations once,
/// and which one each scene runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimTiles {
    pub sets: Vec<AnimSet>,
    /// By scene (an index of [`super::Program::scenes`]), the set it runs.
    pub scenes: Vec<Option<usize>>,
}

/// The declarations one scene's state holds, most: the cartridge keeps
/// two bytes of each.
pub const MAX_DECLS: usize = 8;
