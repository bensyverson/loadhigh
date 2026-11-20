//! A stored text's descriptor in ROM (ldh-gb text_store.rs, textstore.asm).

use serde::{Deserialize, Serialize};

/// A stored text's descriptor (04 ▸ A stored text in the interpreter;
/// patterns.md Errata 212): its pieces in order. A text value is two
/// bytes, the descriptor's number (`0` the empty text, `n` the
/// `Program::text_descs[n - 1]`), then the copies of its holes that named
/// a local or a parameter when stored, each at an offset past those two.
pub type TextDesc = Vec<DescPiece>;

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
}
