//! The members of an array of known length (rulings ▸ Forty-sixth round
//! 10, question 193): `len`, a constant (03 ▸ Arrays), on every declared
//! array, table and sprite frame list, and nothing else, so `xs.nosuch` is
//! D-UNKNOWN-NAME, named by the written path, since an array's type is no
//! qualifier (`u8[4].nosuch` would name nothing a program can write).
//!
//! `len` is a `u8` up to 255 and a `u16` past that, the smallest unsigned
//! type holding it, as a table's `len` was a `u8`. A pool's or a protocol's
//! live actors (an array of unknown length) have `count`, a `u8`, and
//! `first`, the element made optional; any other member of theirs is left
//! as it was.

/// The one member of an array.
pub(crate) const LEN: &str = "len";
