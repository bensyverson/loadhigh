//! The save record a program's `saved` vars and canvases make (05 ▸
//! Save/SRAM, Revision 690 and 1626): the layout of their slots in SRAM
//! and each record, which ldh-gb's save code walks. The format is
//! [`crate::sav`]'s.

use serde::{Deserialize, Serialize};

/// The memory symbol of the save routines' working words, which ldh-lower
/// places in WRAM where some code saves, restores or asks `has_save`, and
/// ldh-gb's saves.asm names a byte at a time (patterns.md Errata 298).
pub const SAVE_WORDS: &str = "wSavWords";
/// Its bytes: the slot, the table entry, the vars left, the stride, the
/// slot's end, the record's length, the segment list, the WRAM cursor and
/// the SRAM bank.
pub const SAVE_WORDS_BYTES: u16 = 15;
/// The memory symbol of the save code's glyph scratch (question 996
/// (a)): a stored value a wide text place holds is shown into it, then
/// its glyphs mapped to the record's scalars.
pub const SAV_TEXT: &str = "wSavText";
/// Its bytes: the most glyphs a text shows (ldh-tables
/// MAX_TEXT_GLYPHS).
pub const SAV_TEXT_BYTES: u16 = ldh_tables::MAX_TEXT_GLYPHS;

/// The program's `saved` vars and their slots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saves {
    /// The slots this build lays out ([`crate::sav::Layout`]).
    pub slots: u8,
    /// Each slot's bytes: the records and the end tag, or under `game {
    /// save_slots: N }` the save RAM past the header divided by N.
    pub stride: u16,
    /// Each record in the order it takes in a slot: the `saved` vars in
    /// name order, then the `saved` canvases in declaration order, each a
    /// [`VarSeg::Canvas`] (ldh-ir canvas.rs ▸ `save_tag`).
    pub vars: Vec<SavedVar>,
}

/// A `saved` var's record: its tag ([`crate::sav::tag`]), where its WRAM
/// image lies, its record value's bytes, and how its WRAM image's bytes
/// turn into them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedVar {
    pub tag: u16,
    pub address: u16,
    /// The var's record value's bytes ([`crate::sav::image_len`]): its
    /// WRAM image's, except a text leaf's, which is its glyphs' codes.
    pub bytes: u16,
    /// The var's WRAM image in order: raw byte runs, copied as they are,
    /// and text leaves, which save and restore through the build's glyph
    /// table (ldh-gb saves.asm). Empty for a var whose record value is
    /// its WRAM image whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub segs: Vec<VarSeg>,
}

/// One stretch of a `saved` var's WRAM image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarSeg {
    /// `len` bytes at `off` past the var's address, copied as they are.
    Raw { off: u16, len: u16 },
    /// A text leaf at `off`: a descriptor, a count and 128 glyph numbers,
    /// whose record is its glyphs' codes ([`crate::sav::glyph_code`]).
    Text { off: u16 },
    /// A `saved` canvas's buffer, `len` bytes copied as they are; a
    /// restore that finds its record marks every tile of canvas `handle`
    /// (its index in [`super::Program::canvases`]) dirty (05 ▸
    /// Save/SRAM, Revision 1544). A canvas's record is this one segment.
    Canvas { handle: u8, len: u16 },
}

impl SavedVar {
    /// Whether some leaf of it is a text, whose record reads the build's
    /// glyph table.
    pub fn holds_text(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, VarSeg::Text { .. }))
    }
}

impl Saves {
    /// The [`crate::sav::Layout`] the slots follow.
    pub fn layout(&self) -> crate::sav::Layout {
        crate::sav::Layout {
            slots: self.slots,
            stride: self.stride,
        }
    }

    /// The bytes the var's WRAM image takes, its segments' sum.
    pub fn wram_bytes(v: &SavedVar) -> u16 {
        v.segs.iter().fold(0, |at, s| {
            at + match s {
                VarSeg::Raw { len, .. } | VarSeg::Canvas { len, .. } => *len,
                // A descriptor, a count and 128 glyphs.
                VarSeg::Text { .. } => 131,
            }
        })
    }

    /// Whether some record holds a text leaf (question 996 (a)).
    pub fn holds_text(&self) -> bool {
        self.vars.iter().any(SavedVar::holds_text)
    }
}
