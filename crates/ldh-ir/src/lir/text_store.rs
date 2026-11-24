//! A stored text's descriptor in ROM (ldh-gb text_store.rs, textstore.asm).

use serde::{Deserialize, Serialize};

/// A stored text's descriptor (04 ▸ A stored text in the interpreter;
/// patterns.md Errata 212): its pieces in order. A text value is two
/// bytes, the descriptor's number (`0` the empty text, `n` the
/// `Program::text_descs[n - 1]`), then the copies of its holes that named
/// a local or a parameter when stored, each at an offset past those two.
pub type TextDesc = Vec<DescPiece>;

/// The glyphs a stored template copies of a text value at most (rulings ▸
/// Hundred-fifteenth round 1; question 862 (b)'s bound for a text).
pub const GLYPH_COPY: u16 = 128;

/// The characters a hole writes, in any format (ldh-gb textfixed.asm ▸
/// GlyphFixed): the digits and signs the game font's hole routines show,
/// which no literal spells. One definition for both readers — the
/// numbering, where they count 0 and follow the literals' glyphs
/// (ldh-lower glyphs.rs ▸ `number`), and the list a host hands a restore
/// (ldh-ir [`crate::sav::save_glyphs`]).
pub const HOLE_GLYPHS: [char; 14] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '-', '.', '+', ' ',
];

/// One piece of a [`TextDesc`]: a literal, a hole read when shown from a
/// fixed address, or a hole copied when stored, at `offset` into the copies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DescPiece {
    Lit(usize),
    U8 {
        address: u16,
    },
    U16 {
        address: u16,
        width: u8,
    },
    /// The text place at `address`, shown as it shows then.
    Text {
        address: u16,
    },
    Name {
        address: u16,
        names: Vec<usize>,
    },
    CopyU8 {
        offset: u8,
    },
    CopyU16 {
        offset: u8,
        width: u8,
    },
    CopyName {
        offset: u8,
        names: Vec<usize>,
    },
    /// A fixed-point value of `bytes` bytes (2 an `fx`, 3 a `px`) read
    /// now (patterns.md Errata 241).
    Fixed {
        address: u16,
        bytes: u8,
        show: super::FixedShow,
    },
    CopyFixed {
        offset: u8,
        bytes: u8,
        show: super::FixedShow,
    },
    /// An integer of type `ty` read now whose format is not a `U8`'s or
    /// a `U16`'s (patterns.md Errata 320).
    Int {
        address: u16,
        #[serde(with = "super::scalar")]
        ty: ldh_tables::Scalar,
        show: super::FixedShow,
    },
    CopyInt {
        offset: u8,
        #[serde(with = "super::scalar")]
        ty: ldh_tables::Scalar,
        show: super::FixedShow,
    },
    /// A text copied as its glyphs when stored (04 Revision 1133): at
    /// `offset` into the copies, a count, then that many glyphs, at most
    /// [`GLYPH_COPY`].
    CopyGlyphs {
        offset: u8,
    },
    /// A hole that is an element of a base at an index (04
    /// Revision 1130): `shown` (a `U8`, `U16`, `Text`, `Name`, `Fixed` or
    /// `Int`, its `address` unused) read at the place [`ElemAt`] computes
    /// when shown.
    Elem {
        at: ElemAt,
        shown: Box<DescPiece>,
    },
}

impl DescPiece {
    /// What the piece shows: an [`DescPiece::Elem`]'s inner piece, else
    /// itself.
    pub fn shown(&self) -> &DescPiece {
        match self {
            DescPiece::Elem { shown, .. } => shown,
            d => d,
        }
    }
}

/// Where an [`DescPiece::Elem`]'s place is: `base` plus `offset`, plus
/// the index times `stride`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElemAt {
    pub base: ElemBase,
    pub offset: u16,
    pub stride: u16,
    pub index: ElemIndex,
}

/// An element's base: a place at a fixed address, or a constant table in
/// ROM (`Program::tables`, kept in ROM0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElemBase {
    Abs(u16),
    Table(usize),
}

/// An element's index: none (a constant one is in the offset), an
/// integer read when shown from a fixed address, or one copied when
/// stored at an offset into the copies; `wide` for a `u16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElemIndex {
    None,
    At { address: u16, wide: bool },
    Copy { offset: u8, wide: bool },
}
