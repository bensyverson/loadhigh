//! Sprites on the cartridge (04 §7 ▸ Sprites; 06 ▸ Memory layout, ▸
//! Interrupts step 2): the art a host converted, as the lowering takes it
//! ([`SheetArt`]), and what the lowering made of it ([`Sprites`]): the
//! sheets' tiles placed in video memory, each sheet's objects per frame,
//! and which kind draws which sheet. Phase 6 builds the shadow OAM from
//! these each tick, and the VBlank handler copies it by DMA.

use serde::{Deserialize, Serialize};

/// One `sprite` declaration's converted art (09 ▸ Shared types across the
/// seam), in the converter's terms but no type of its own: the host makes
/// it from gbcli's answer, so the lowering stays free of gbcli's types.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetArt {
    /// The declaration's name.
    pub name: String,
    /// The sheet's tile data, 16 bytes an 8x8 tile, as the conversion kept
    /// it.
    pub tiles: Vec<u8>,
    /// A frame's size in pixels as converted: a frame whose height is no
    /// multiple of 16 is padded to the next (question 565).
    pub width: u16,
    pub height: u16,
    /// Each frame's objects, rows top to bottom and each row left to
    /// right, a fully clear unit left out (the interpreter's order, 04 §7
    /// ▸ Sprites).
    pub frames: Vec<Vec<ArtObject>>,
}

/// One 8x16 object of a frame: where it sits in the frame, its top tile in
/// the sheet's data, and the converter's flips of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtObject {
    pub dx: u16,
    pub dy: u16,
    pub tile: u16,
    pub flip_x: bool,
    pub flip_y: bool,
}

/// The program's sprites as lowered: present when some kind draws a sheet
/// whose art was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sprites {
    /// The object tile id the sheets' data starts at, in the objects' own
    /// block (`$8000`-based; 0 as the lowering places them), numbered
    /// apart from the background's ids (06 ▸ Memory layout ▸ VRAM).
    pub first_tile: u16,
    /// Every sheet's tile data in sheet order, each sheet starting on an
    /// even tile (an 8x16 object's top tile is even).
    pub tiles: Vec<u8>,
    pub sheets: Vec<Sheet>,
    /// Each kind's sheet, by its index in [`super::Program::kinds`]; None
    /// for a kind with no sprite or none whose art was given.
    pub kinds: Vec<Option<usize>>,
    /// The screen in pixels and the objects the table holds, from the
    /// target's profile.
    pub screen_width: u16,
    pub screen_height: u16,
    pub objects: u8,
    /// Each parted sprite whose composed art the build holds, by asset
    /// index (04 §7 ▸ Sprite parts).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<super::SpriteParts>,
}

/// One sheet: its frame size and each frame's objects, tiles numbered in
/// video memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub width: u16,
    pub height: u16,
    pub frames: Vec<Vec<Object>>,
}

/// One object of a frame, as phase 6 places it for an unflipped actor;
/// a flipped actor mirrors its column and its X flip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Object {
    pub dx: u16,
    pub dy: u16,
    pub tile: u8,
    pub flip_x: bool,
    pub flip_y: bool,
}

/// One animation of a kind's sprite for phase 6's step (04 §7 ▸
/// Animation; patterns.md Errata 22): the `anim` byte that plays it (its
/// first frame + 1), and the frame shown at each count of its cycle, the
/// cycle `ticks.len()` long, which the one-byte `anim_t` counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anim {
    pub code: u8,
    pub ticks: Vec<u8>,
}
