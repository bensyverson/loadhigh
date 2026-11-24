//! Canvases as both executors lay them out (04 §7 ▸ Canvases; 06 ▸ Memory
//! layout ▸ Canvases, Revision 1545): the one reading the interpreter, the
//! lowering and the oracle share, so a canvas's bytes, its tile order,
//! where it lives and its checksum cannot drift between them.
//!
//! - **The buffer** is 16 bytes a tile in the tile-data format (two bit
//!   planes a pixel row, the low plane first, bit 7 the leftmost pixel; an
//!   ink's bit 0 in the low plane and bit 1 in the high). Its tiles are
//!   numbered column by column, tile (tx, ty) being `tx × rows + ty`, so a
//!   column of pixels is one run of bytes two apart (05-kernel-draw ▸ Cost:
//!   `vline`), and the trickle's tile order is that numbering.
//! - **Where it lives**: in the scene union, reset to ink 0 at each start
//!   of its scene, when it is not `saved`, one scene alone names it, and
//!   no handle to it flows (04 §7 ▸ Canvases, Revision 1660: every mention
//!   of it in the program is the canvas argument of a canvas built-in or
//!   field or of `blit`, [`handles::flowed`]); otherwise with the `var`s,
//!   ink 0 from power-on. [`Naming`] is the reading of "names" 04
//!   Revision 1594 states: a scene's start and code, the code of each
//!   kind it can hold, and every callable and default those reach, solved
//!   once for all scenes, any mention of the canvas's name counting;
//!   ldh-check's D-CANVAS-SIZE reads the same one.
//! - **The trace's `sum`** is [`sum`] of the buffer's bytes in order, on
//!   both sides (06 ▸ Trace format ▸ Canvases in the trace).
//! - **Its save record** is its buffer, tagged by its name and size
//!   ([`save_tag`]), after the saved `var`s' records, canvases in
//!   declaration order.

pub mod handles;
mod naming;
pub mod stamps;

use std::collections::HashSet;

use crate::ast::{AssetData, AssetId, Program, SceneId};

pub use naming::Naming;

/// A tile's bytes in the buffer.
pub const TILE_BYTES: usize = 16;

/// One canvas: its asset, its size in tiles, whether it is `saved`, and
/// the scene whose state it is, if it is one scene's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub asset: AssetId,
    /// Its width in tiles.
    pub cols: u8,
    /// Its height in tiles.
    pub rows: u8,
    pub saved: bool,
    /// The scene whose state it is: the one scene that names it, when it
    /// is not `saved` and no handle to it flows. None for program state.
    pub scene: Option<SceneId>,
}

impl Canvas {
    /// Its tiles.
    pub fn tiles(&self) -> u16 {
        u16::from(self.cols) * u16::from(self.rows)
    }

    /// Its buffer's bytes.
    pub fn bytes(&self) -> usize {
        usize::from(self.tiles()) * TILE_BYTES
    }

    /// Its width in pixels.
    pub fn width(&self) -> u16 {
        u16::from(self.cols) * 8
    }

    /// Its height in pixels.
    pub fn height(&self) -> u16 {
        u16::from(self.rows) * 8
    }

    /// The tile pixel (`x`, `y`) is in, by the column-by-column numbering;
    /// None outside the canvas.
    pub fn tile_of(&self, x: u16, y: u16) -> Option<u16> {
        (x < self.width() && y < self.height()).then(|| (x / 8) * u16::from(self.rows) + y / 8)
    }

    /// The buffer offset of pixel (`x`, `y`)'s low-plane byte (its high
    /// plane's is the next) and its bit's mask; None outside the canvas.
    pub fn pixel_at(&self, x: u16, y: u16) -> Option<(usize, u8)> {
        let t = self.tile_of(x, y)?;
        let at = usize::from(t) * TILE_BYTES + usize::from(y % 8) * 2;
        Some((at, 0x80 >> (x % 8)))
    }

    /// The map cell of the canvas's tile at (`col`, `row`) of it, as the
    /// tile's number among the canvas's own (what `blit` writes, offset by
    /// the canvas's first slot).
    pub fn tile_at_cell(&self, col: u8, row: u8) -> u16 {
        u16::from(col) * u16::from(self.rows) + u16::from(row)
    }
}

/// A program's canvases, in declaration order, and which scenes name each.
#[derive(Default)]
pub struct CanvasSet {
    pub list: Vec<Canvas>,
    pub naming: Naming,
}

/// Every canvas of `p`, in declaration order, and the scenes naming each.
pub fn canvases(p: &Program) -> CanvasSet {
    let decls: Vec<(AssetId, u8, u8, bool)> = crate::ast::declaration_order(p)
        .into_iter()
        .filter_map(|d| match d.data {
            AssetData::Canvas { size, saved } => {
                let id = p.assets.iter().position(|a| std::ptr::eq(a, d))?;
                let cols = u8::try_from(size.width / 8).ok()?;
                let rows = u8::try_from(size.height / 8).ok()?;
                Some((AssetId(id as u32), cols, rows, saved))
            }
            _ => None,
        })
        .collect();
    if decls.is_empty() {
        return CanvasSet::default();
    }
    let ids: HashSet<AssetId> = decls.iter().map(|d| d.0).collect();
    let naming = Naming::new(p, &ids);
    let flowed = handles::flowed(p, &ids);
    let list = decls
        .into_iter()
        .map(|(asset, cols, rows, saved)| {
            let mut by = naming.scenes_naming(asset);
            let shared = saved || flowed.contains(&asset);
            let scene = match (shared, by.next(), by.next()) {
                (false, Some(s), None) => Some(s),
                _ => None,
            };
            Canvas {
                asset,
                cols,
                rows,
                saved,
                scene,
            }
        })
        .collect();
    CanvasSet { list, naming }
}

/// The trace's 16-bit checksum of a canvas's buffer (06 ▸ Trace format ▸
/// Canvases in the trace): CRC-16/CCITT-FALSE over its bytes in order
/// (polynomial 0x1021, from 0xFFFF, no reflection), so a pixel moved, not
/// only one changed, changes it.
pub fn sum(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// A `saved` canvas's record tag in the save image: [`crate::sav::tag`]
/// of its name and its size's form (`canvas128x96`), so a canvas resized
/// keeps no old pixels.
pub fn save_tag(name: &str, c: &Canvas) -> u16 {
    crate::sav::tag(name, &format!("canvas{}x{}", c.width(), c.height()))
}
