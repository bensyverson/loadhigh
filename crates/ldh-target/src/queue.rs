//! The write queue's shaping function (04 §7 ▸ Commit groups; 06 ▸ The
//! target seam): how a background write becomes queue entries and what a
//! tick's group is charged against B. Both executors call it, so the
//! interpreter's replay of the drain and the ROM's agree item for item; it
//! lives with the profile because page splits are the target's.
//!
//! Built so far: the visible lane's entries and group (rulings ▸ Second
//! round 1; 04 §7). The `double` lane's hidden entries, flips and twins are
//! not, since no construct of the typed AST queues a flip yet (open
//! question 450). Each item's physical size, which decides when a full
//! queue blocks an append, is ring.rs's ([`crate::QueueRing`]).

use crate::{Maps, WriteBudget};

/// A background write as a statement makes it: `length` bytes from
/// `address` in video memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    pub address: u16,
    pub length: u16,
}

/// One queue entry, `(address, length, bytes…)` in the ROM's queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub address: u16,
    pub length: u16,
}

impl WriteBudget {
    /// `w` as the entries it is queued as, in order: one, split where it
    /// would cross a page so each lies within one; none for an empty write.
    pub fn shape(&self, w: Write) -> Vec<Entry> {
        self.pieces(w, u32::MAX)
    }

    /// `w`, one byte repeated, as the fill entries it is queued as: split
    /// where it would cross a page, as [`WriteBudget::shape`] splits a
    /// copy, and into runs of at most the ring's `fill_max` (question 812
    /// (b)). Each is charged as a copy of its length is.
    pub fn shape_fill(&self, w: Write) -> Vec<Entry> {
        self.pieces(w, u32::from(self.ring.fill_max))
    }

    /// `w` in pieces within a page, each at most `most` bytes.
    fn pieces(&self, w: Write, most: u32) -> Vec<Entry> {
        let page = self.page_bytes;
        let mut out = Vec::new();
        let (mut at, mut left) = (u32::from(w.address), u32::from(w.length));
        while left > 0 {
            let room = page - at % page;
            let n = left.min(room).min(most);
            out.push(Entry {
                // A piece is at most a page; an address past $FFFF wraps,
                // as the ROM's 16-bit one does.
                address: at as u16,
                length: n as u16,
            });
            at += n;
            left -= n;
        }
        out
    }

    /// What `e` is charged against B: its length plus E.
    pub fn charge(&self, e: Entry) -> u32 {
        u32::from(e.length) + self.entry
    }

    /// How many streamed tiles of `tile_bytes` a tick queues, last in
    /// phase 6, when everything else it is charged (its header included)
    /// and the entries still waiting from earlier ticks come to `charged`:
    /// max(0, ⌊(B − w) ÷ (tile + E)⌋) (04 §7 ▸ Tile data under `seamless`
    /// ▸ The order). They then land in that tick's drain.
    pub fn stream_share(&self, tile_bytes: u16, charged: u32) -> u32 {
        self.budget.saturating_sub(charged) / (u32::from(tile_bytes) + self.entry)
    }

    /// The tileset stream's share of a tick: [`WriteBudget::stream_share`]
    /// capped at [`WriteBudget::stream_limit`]. The share bounds the
    /// drain, not the tick's cycles: a streamed tile costs about 550
    /// M-cycles to queue, so seven would overrun a tick that also starts
    /// notes, while four fit one. The parted sprites' step keeps its own
    /// share after this, taking what the drain's room leaves.
    pub fn tiles_share(&self, tile_bytes: u16, charged: u32) -> u32 {
        self.stream_share(tile_bytes, charged)
            .min(self.stream_limit)
    }

    /// The part stream's share of a tick: how many units of
    /// [`WriteBudget::part_charge`] fit what `charged` leaves of B (04 §7
    /// ▸ Sprite parts). A unit's charge covers its handler, not only its
    /// copy, which is why it is not a length plus E.
    pub fn part_share(&self, charged: u32) -> u32 {
        self.budget
            .saturating_sub(charged)
            .checked_div(self.part_charge)
            .unwrap_or(0)
    }

    /// The part stream's share of a tick: [`WriteBudget::part_share`]
    /// capped at [`WriteBudget::parts_limit`]. The cap is the tick's own
    /// cost: each unit's lookup and append costs about 830 M-cycles on top
    /// of the scan that finds it, more than a tick the app has not filled
    /// has to spare.
    pub fn parts_share(&self, charged: u32) -> u32 {
        self.part_share(charged).min(self.parts_limit)
    }

    /// A tick's visible-lane group as the charges of its items in drain
    /// order: the group header H, then each entry's; nothing for a tick
    /// that queued no entry, since a lane's header is appended only when
    /// it has one.
    pub fn group(&self, entries: &[Entry]) -> Vec<u32> {
        if entries.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(entries.len() + 1);
        out.push(self.group_header);
        out.extend(entries.iter().map(|e| self.charge(*e)));
        out
    }
}

impl Maps {
    /// The address of the tile cell at (`col`, `row`) of hardware map
    /// `map`: the maps lie one after another from [`Maps::base`], each
    /// `height_tiles` rows of `width_tiles` bytes. None for a cell or map
    /// the hardware does not have.
    pub fn cell_address(&self, map: u8, col: u16, row: u16) -> Option<u16> {
        if map >= self.count || col >= self.width_tiles || row >= self.height_tiles {
            return None;
        }
        let size = u32::from(self.width_tiles) * u32::from(self.height_tiles);
        let at = u32::from(self.base)
            + u32::from(map) * size
            + u32::from(row) * u32::from(self.width_tiles)
            + u32::from(col);
        u16::try_from(at).ok()
    }
}
