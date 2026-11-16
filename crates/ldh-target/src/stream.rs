//! The camera streamer's geometry (05 ▸ Camera and streaming, ▸ Spawn
//! points in maps): which map columns the hardware map's ring holds for a
//! camera position, the columns a move gains, the writes that draw one,
//! and where the activation band and the despawn line lie. Both executors
//! call these, so the ROM's streamer writes the same columns in the same
//! ticks and spawns and despawns at the same camera positions as the
//! interpreter's (crates/ldh-interp/src/stream.rs).
//!
//! Positions are whole pixels in the map, the camera's its left edge, a
//! fraction floored. The readings where 05 is open (the ring's lead, the
//! band behind the left edge) are 05 Revision 563's, applied provisionally.

use std::ops::Range;

use crate::{Profile, Write};

/// How many tile columns the ring keeps behind the camera's first one; the
/// rest of the ring is ahead (on `dmg`, 32 − 21 − 5 = 6 past the right
/// edge's column), so a move either way meets drawn columns.
pub const RING_BEHIND: u16 = 5;

/// How far past each edge of the screen the activation band reaches, in
/// tiles (specs ▸ 6, X4: "within 2 tiles of the screen's right edge").
pub const BAND_TILES: u16 = 2;

/// How far behind the screen's left edge an actor from a spawn point is
/// despawned, in tiles (specs ▸ 6: "falls 4 tiles behind the left edge").
pub const DESPAWN_TILES: u16 = 4;

impl Profile {
    /// The first map tile column the ring holds with the camera at
    /// `camera_x`, in a map `map_cols` tiles wide, wider than the hardware
    /// map: [`RING_BEHIND`] columns behind the camera's first, held within
    /// the map.
    pub fn ring_start(&self, camera_x: i64, map_cols: u16) -> u16 {
        let first = camera_x.max(0) / i64::from(self.screen.tile_px);
        let last = i64::from(map_cols.saturating_sub(self.maps.width_tiles));
        // Within 0 to `last`, a u16.
        (first - i64::from(RING_BEHIND)).clamp(0, last) as u16
    }

    /// The map columns a ring starting at `from` gains when it starts at
    /// `to` instead, left to right: those in the new ring and not the old,
    /// the whole new ring when the move is past it.
    pub fn ring_gains(&self, from: u16, to: u16) -> Range<u16> {
        let w = self.maps.width_tiles;
        if to > from {
            from.saturating_add(w).max(to)..to.saturating_add(w)
        } else {
            to..from.min(to.saturating_add(w))
        }
    }

    /// The writes that draw map tile column `col`, `rows` tiles tall, into
    /// the ring: one byte a row, top to bottom, at hardware column `col`
    /// modulo the map's width in the first hardware map, since a column's
    /// cells are a map row apart. Rows past the hardware map have none.
    pub fn column_writes(&self, col: u16, rows: u16) -> Vec<Write> {
        let c = col % self.maps.width_tiles;
        (0..rows)
            .filter_map(|r| self.maps.cell_address(0, c, r))
            .map(|address| Write { address, length: 1 })
            .collect()
    }

    /// Whether a span `width` pixels wide from `x` lies in the activation
    /// band with the camera at `camera_x`: it overlaps the screen widened
    /// by [`BAND_TILES`] on each side.
    pub fn in_band(&self, camera_x: i64, x: i64, width: i64) -> bool {
        let reach = i64::from(BAND_TILES * self.screen.tile_px);
        let right = camera_x + i64::from(self.screen.width_px()) + reach;
        x < right && x + width > camera_x - reach
    }

    /// Whether an actor whose right edge is at `right` is despawned with
    /// the camera at `camera_x`: wholly [`DESPAWN_TILES`] or more behind
    /// the screen's left edge.
    pub fn behind(&self, camera_x: i64, right: i64) -> bool {
        right <= camera_x - i64::from(DESPAWN_TILES * self.screen.tile_px)
    }
}
