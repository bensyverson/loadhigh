//! A parted sprite as the converter composes it (09 ▸ Sprite parts; 04 §7
//! ▸ Sprite parts ▸ What the build stores): each distinct composed 8x16
//! unit once, the video-memory slots its frames' cells share, and for each
//! slot an index from the look to the unit it shows. The host makes it from
//! the converted sheets (ldh-assets' `parts`), and both executors read this
//! one type: the lowering for the store, the slots and the frames' object
//! entries, and the interpreter's host for each part's stream count.

use serde::{Deserialize, Serialize};

/// The bytes of one 8x16 unit: its top tile, then its bottom one.
pub const UNIT_BYTES: usize = 32;

/// One parted sprite's composed art.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartsArt {
    /// The sprite declaration's name.
    pub name: String,
    /// A frame's size in pixels as converted (09 ▸ The pipeline).
    pub width: u16,
    pub height: u16,
    /// Each part's variant count, in declaration order; the first part's
    /// variants are the rows of the sprite's own sheet.
    pub variants: Vec<u16>,
    /// Each distinct composed unit, [`UNIT_BYTES`] apiece, in the order
    /// the slots' entries first name them.
    pub units: Vec<u8>,
    /// The slots, by unit position in reading order and, at a position,
    /// by the first frame that takes each.
    pub slots: Vec<PartSlot>,
    /// Each declared frame's objects, rows top to bottom and each row left
    /// to right: a cell's offset in the frame and its slot. A cell no look
    /// paints has none.
    pub frames: Vec<Vec<SlotObject>>,
}

/// One video-memory slot, two tiles holding one 8x16 unit, whatever unit
/// the look puts there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartSlot {
    /// Bit `i` set when part `i` draws in the slot: the first part always,
    /// a later part when any of its variants paints a pixel at the slot's
    /// position (09 ▸ Sprite parts, Revision 27).
    pub mask: u8,
    /// One entry for each combination of the variants of the parts in
    /// `mask`, mixed radix in declaration order, the first such part the
    /// most significant digit: the unit shown, None where the look leaves
    /// the slot blank.
    pub entries: Vec<Option<u16>>,
}

/// One object of a parted sprite's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotObject {
    pub dx: u16,
    pub dy: u16,
    pub slot: u16,
}

impl PartsArt {
    /// The unit slot `slot` shows under `look`, one variant of every part
    /// in declaration order; None where it is blank.
    pub fn entry(&self, slot: usize, look: &[u16]) -> Option<u16> {
        let s = self.slots.get(slot)?;
        let mut at = 0usize;
        for (i, &n) in self.variants.iter().enumerate() {
            if s.mask & (1 << i) != 0 {
                at = at * usize::from(n) + usize::from(*look.get(i)?);
            }
        }
        *s.entries.get(at)?
    }

    /// The tiles part `part` draws in, two a slot whose mask holds it: the
    /// most an assignment of it streams (04 §7 ▸ Sprite parts, Revision
    /// 168; question 484 (a)), the interpreter's per-part count.
    pub fn part_tiles(&self, part: usize) -> u32 {
        let n = self
            .slots
            .iter()
            .filter(|s| s.mask & (1 << part) != 0)
            .count();
        2 * n as u32
    }

    /// Unit `unit`'s bytes.
    pub fn unit(&self, unit: u16) -> &[u8] {
        let at = usize::from(unit) * UNIT_BYTES;
        &self.units[at..at + UNIT_BYTES]
    }

    /// How many units the store holds.
    pub fn unit_count(&self) -> usize {
        self.units.len() / UNIT_BYTES
    }
}

/// A parted sprite on the ROM (04 §7 ▸ Sprite parts): where its look's
/// word is, where its slots start in video memory, its composed art, and
/// which scenes hold it, from the one table both executors read
/// (ldh-lower's `holds`, question 803 (a)).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteParts {
    /// Its index among the program's parted sprites, by asset index:
    /// `Op::PartSet`'s and `Op::PartPending`'s `sprite`.
    pub sprite: u8,
    /// Its word in WRAM: each part's variant, then each part's tiles left
    /// to stream, then a byte set while its slots wait to be loaded whole
    /// with the display off.
    pub word: u16,
    /// Slot 0's top tile in the `$8000` block; slot `s` is two tiles on.
    pub first_tile: u16,
    /// Whether each scene, in walk order, holds the sprite.
    pub held: Vec<bool>,
    pub art: PartsArt,
}

/// A parted sprite's look word as the trace reads it (06 ▸ Trace format ▸
/// Streaming in the trace): each part's byte, at the word plus the part's
/// index, holds its variant's index. Every parted sprite has one, whether
/// or not the build holds its art.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// The sprite declaration's name.
    pub sprite: String,
    /// The word's address, `wLook_<sprite>`.
    pub word: u16,
    /// Each part in declaration order.
    pub parts: Vec<LookPart>,
}

/// One part of a [`Look`]: its name and its variants' names in
/// declaration order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookPart {
    pub name: String,
    pub variants: Vec<String>,
}
