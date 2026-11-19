//! The camera streamer's geometry (05 ▸ Camera and streaming, ▸ Spawn
//! points in maps): which map columns and rows the hardware map's ring
//! holds for a camera position, the lines a move gains and the order they
//! are drawn in, the writes that draw part of one and how much of it fits
//! a tick's room, and where the activation band and the despawn line lie.
//! Both executors call these, so the ROM's streamer writes the same cells
//! in the same ticks and spawns and despawns at the same camera positions
//! as the interpreter's (crates/ldh-interp/src/stream.rs).
//!
//! Positions are whole pixels in the map, the camera's its top-left
//! corner, a fraction floored. The ring is the hardware map's 32 × 32 on
//! both axes (rulings ▸ Ninety-ninth round 1, question 728); its lead and
//! catch-up are question 729's (rulings ▸ Ninety-ninth round 2).

use std::ops::Range;

use crate::{Profile, Write};

/// How many tile columns (rows) the ring keeps behind the camera's first
/// one; the rest of the ring is ahead (on `dmg`, 32 − 21 − 5 = 6 columns
/// past the right edge's, 32 − 19 − 5 = 8 rows past the bottom edge's), so
/// a move either way meets drawn lines.
pub const RING_BEHIND: u16 = 5;

/// How far past each edge of the screen the activation band reaches, in
/// tiles (specs ▸ 6, X4: "within 2 tiles of the screen's right edge").
pub const BAND_TILES: u16 = 2;

/// How far past an edge of the screen an actor from a spawn point is
/// despawned, in tiles (specs ▸ 6: "falls 4 tiles behind the left edge";
/// past every scrolled edge by question 728's ruling).
pub const DESPAWN_TILES: u16 = 4;

/// One of the map's two axes: x, along which columns follow one another,
/// or y, along which rows do. A line on axis x is a map column, one on
/// axis y a map row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Axis {
    X,
    Y,
}

/// Which axes a map scrolls on: the band and the despawn line exist on
/// each axis the map is larger than the screen along (question 728).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scrolls {
    pub x: bool,
    pub y: bool,
}

impl Profile {
    /// The hardware map's length along `axis`, in tiles: the ring's.
    pub fn ring_len(&self, axis: Axis) -> u16 {
        match axis {
            Axis::X => self.maps.width_tiles,
            Axis::Y => self.maps.height_tiles,
        }
    }

    fn screen_px(&self, axis: Axis) -> i64 {
        i64::from(match axis {
            Axis::X => self.screen.width_px(),
            Axis::Y => self.screen.height_px(),
        })
    }

    /// Which axes a map of `cols` × `rows` tiles scrolls on.
    pub fn scrolls(&self, cols: u16, rows: u16) -> Scrolls {
        Scrolls {
            x: cols > self.screen.width_tiles,
            y: rows > self.screen.height_tiles,
        }
    }

    /// Whether a map `len` tiles long on `axis` is held as a ring on it:
    /// longer than the hardware map.
    pub fn ringed(&self, axis: Axis, len: u16) -> bool {
        len > self.ring_len(axis)
    }

    /// The first map line on `axis` the ring holds with the camera at
    /// `camera` on that axis, in a map `len` tiles long on it:
    /// [`RING_BEHIND`] lines behind the camera's first, held within the
    /// map; 0 for a map the hardware map holds whole on that axis.
    pub fn ring_start(&self, axis: Axis, camera: i64, len: u16) -> u16 {
        let first = camera.max(0) / i64::from(self.screen.tile_px);
        let last = i64::from(len.saturating_sub(self.ring_len(axis)));
        // Within 0 to `last`, a u16.
        (first - i64::from(RING_BEHIND)).clamp(0, last) as u16
    }

    /// The map lines on `axis` a ring starting at `from` gains when it
    /// starts at `to` instead, in the order the camera meets them: a move
    /// right (down) gains them left to right (top to bottom), a move left
    /// (up) right to left (bottom to top); the whole new ring when the
    /// move is past the old one.
    pub fn ring_gains(&self, axis: Axis, from: u16, to: u16) -> Vec<u16> {
        let w = self.ring_len(axis);
        if to > from {
            (from.saturating_add(w).max(to)..to.saturating_add(w)).collect()
        } else {
            (to..from.min(to.saturating_add(w))).rev().collect()
        }
    }

    /// The writes that draw `cells` (map indices along the line: rows of a
    /// column, columns of a row) of map line `index` on `axis` into the
    /// ring, in map order, each cell at its map index modulo the hardware
    /// map's length on its axis in the first hardware map. A column's
    /// cells are a map row apart, so one write of one byte each; a row's
    /// are consecutive bytes, so one write a run, split where the
    /// hardware map's row wraps. Cells past the hardware map have none.
    pub fn line_writes(&self, axis: Axis, index: u16, cells: Range<u16>) -> Vec<Write> {
        let (w, h) = (self.maps.width_tiles, self.maps.height_tiles);
        match axis {
            Axis::X => cells
                .filter_map(|r| self.maps.cell_address(0, index % w, r % h))
                .map(|address| Write { address, length: 1 })
                .collect(),
            Axis::Y => {
                let mut out: Vec<Write> = Vec::new();
                let mut at = cells.start;
                while at < cells.end {
                    let col = at % w;
                    let n = (w - col).min(cells.end - at);
                    if let Some(address) = self.maps.cell_address(0, col, index % h) {
                        out.push(Write { address, length: n });
                    }
                    at += n;
                }
                out
            }
        }
    }

    /// How many of `cells`' leading cells of line `index` on `axis` the
    /// streamer queues in `room` (what B leaves once the tick's other
    /// writes, its header and the entries still waiting are charged, as
    /// tile streaming takes it: [`crate::WriteBudget::stream_share`]):
    /// whole writes while each one's charge, its length + E, fits what is
    /// left, then the part of the next that fits, split where the room
    /// ends (question 729 (b)), so a line is split by cells, never past
    /// the room.
    pub fn line_fit(&self, axis: Axis, index: u16, cells: Range<u16>, room: u32) -> u16 {
        let e = self.write_budget.entry;
        let mut left = room;
        let mut took = 0u16;
        for w in self.line_writes(axis, index, cells) {
            let charge = u32::from(w.length) + e;
            if charge <= left {
                left -= charge;
                took += w.length;
                continue;
            }
            if left > e {
                // Less than the write's length, so a u16.
                took += (left - e) as u16;
            }
            break;
        }
        took
    }

    /// The camera positions on `axis`, whole pixels, with which a span
    /// `len` pixels long from `at` lies in the activation band: it overlaps
    /// the screen widened by [`BAND_TILES`] on each side. The ROM's spawn
    /// points read the band so (leaf wahleh).
    pub fn band_span(&self, axis: Axis, at: i64, len: i64) -> Range<i64> {
        let reach = i64::from(BAND_TILES * self.screen.tile_px);
        // at < camera + screen + reach, and at + len > camera − reach.
        at - self.screen_px(axis) - reach + 1..at + len + reach
    }

    /// The despawn line on `axis` for a span `len` pixels long, as offsets
    /// from the camera, behind then ahead: the span lies wholly
    /// [`DESPAWN_TILES`] or more past either edge of the screen when its
    /// start is at or below camera − behind, or at or past camera + ahead.
    /// The ROM's spawn points read the line so (leaf wahleh).
    pub fn despawn_reach(&self, axis: Axis, len: i64) -> (i64, i64) {
        let reach = i64::from(DESPAWN_TILES * self.screen.tile_px);
        (reach + len, self.screen_px(axis) + reach)
    }

    fn in_band_on(&self, axis: Axis, camera: i64, at: i64, len: i64) -> bool {
        self.band_span(axis, at, len).contains(&camera)
    }

    fn past_on(&self, axis: Axis, camera: i64, at: i64, len: i64) -> bool {
        let (behind, ahead) = self.despawn_reach(axis, len);
        at <= camera - behind || at >= camera + ahead
    }

    /// Whether a box at `at`, `size` pixels, lies in the activation band
    /// with the camera at `camera`: in the band on each axis the map
    /// scrolls on; an axis it does not scroll on holds every position.
    pub fn in_band(
        &self,
        scrolls: Scrolls,
        camera: (i64, i64),
        at: (i64, i64),
        size: (i64, i64),
    ) -> bool {
        (!scrolls.x || self.in_band_on(Axis::X, camera.0, at.0, size.0))
            && (!scrolls.y || self.in_band_on(Axis::Y, camera.1, at.1, size.1))
    }

    /// Whether an actor's box at `at`, `size` pixels, is despawned with
    /// the camera at `camera`: wholly [`DESPAWN_TILES`] or more past
    /// either edge of the screen on an axis the map scrolls on.
    pub fn despawns(
        &self,
        scrolls: Scrolls,
        camera: (i64, i64),
        at: (i64, i64),
        size: (i64, i64),
    ) -> bool {
        (scrolls.x && self.past_on(Axis::X, camera.0, at.0, size.0))
            || (scrolls.y && self.past_on(Axis::Y, camera.1, at.1, size.1))
    }

    /// The map lines on `axis` the screen shows with the camera at
    /// `camera` on that axis, in a map `len` tiles long on it: from the
    /// camera's first tile to the one holding its last pixel.
    pub fn shown_lines(&self, axis: Axis, camera: i64, len: u16) -> Range<u16> {
        let tile = i64::from(self.screen.tile_px);
        let first = camera.max(0) / tile;
        let last = (camera.max(0) + self.screen_px(axis) - 1) / tile;
        // Held within the map's u16 length.
        let clip = |v: i64| v.clamp(0, i64::from(len)) as u16;
        clip(first)..clip(last + 1)
    }
}
