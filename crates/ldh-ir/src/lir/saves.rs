//! The save record a program's `saved` vars make (05 ▸ Save/SRAM,
//! Revision 690): the layout of their slots in SRAM and each var's record,
//! which ldh-gb's save code walks. The format is [`crate::sav`]'s.

use serde::{Deserialize, Serialize};

/// The memory symbol of the save routines' working words, which ldh-lower
/// places in WRAM where some code saves, restores or asks `has_save`, and
/// ldh-gb's saves.asm names a byte at a time (patterns.md Errata 298).
pub const SAVE_WORDS: &str = "wSavWords";
/// Its bytes: the slot, the table entry, the vars left, the stride, the
/// slot's end and the record's length.
pub const SAVE_WORDS_BYTES: u16 = 10;

/// The program's `saved` vars and their slots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saves {
    /// The slots this build lays out ([`crate::sav::Layout`]).
    pub slots: u8,
    /// Each slot's bytes: the records and the end tag, or under `game {
    /// save_slots: N }` the first bank past the header divided by N.
    pub stride: u16,
    /// Each `saved` var, in declaration order: the order its records take
    /// in a slot.
    pub vars: Vec<SavedVar>,
}

/// A `saved` var's record: its tag ([`crate::sav::tag`]), and where its
/// layout image lies in WRAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedVar {
    pub tag: u16,
    pub address: u16,
    pub bytes: u16,
}

impl Saves {
    /// The [`crate::sav::Layout`] the slots follow.
    pub fn layout(&self) -> crate::sav::Layout {
        crate::sav::Layout {
            slots: self.slots,
            stride: self.stride,
        }
    }
}
