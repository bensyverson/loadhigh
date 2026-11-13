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

use ldh_syntax::ast::Name;

use crate::check::Checker;
use crate::ty::{IntTy, Ty};

/// The one member of an array.
pub(crate) const LEN: &str = "len";
/// A pool's live members.
const POOL_COUNT: &str = "count";
/// A pool's live member in the lowest slot, or none (rulings ▸
/// Seventy-ninth round 2).
pub(crate) const POOL_FIRST: &str = "first";

/// The type of the `len` of an array of `n` elements.
pub(crate) fn len_ty(n: u32) -> Ty {
    if IntTy::U8.holds(i64::from(n)) {
        Ty::Int(IntTy::U8)
    } else {
        Ty::Int(IntTy::U16)
    }
}

impl<'a> Checker<'a, '_> {
    /// The type of member `name` of a value of type `base` written
    /// `written`: an array's `len`, or D-UNKNOWN-NAME for any other member
    /// of an array of known length; any other type's member as
    /// `checked_member` types it.
    pub(crate) fn value_member(&mut self, base: &Ty, written: &str, name: Name<'a>) -> Ty {
        // A table's row reads its row record's fields (rulings ▸
        // Forty-eighth round 21).
        if let Ty::Row(table, _) = base {
            let record = self
                .syms
                .tables
                .get(table.as_str())
                .map_or(Ty::Unknown, |t| Ty::Record(t.row.to_owned()));
            return self.checked_member(&record, name);
        }
        // A pool's live members, named or passed (03 ▸ Pool parameters,
        // Revision 130; rulings ▸ Seventy-fourth round 1): at most the
        // object table's 40, a `u8`.
        if let Ty::Array(e, None) = base
            && matches!(**e, Ty::Kind(_) | Ty::Protocol(_))
            && name.text == POOL_COUNT
        {
            return Ty::Int(IntTy::U8);
        }
        if let Ty::Array(e, None) = base
            && matches!(**e, Ty::Kind(_) | Ty::Protocol(_))
            && name.text == POOL_FIRST
        {
            return Ty::Optional(e.clone());
        }
        let Ty::Array(_, Some(n)) = base else {
            return self.checked_member(base, name);
        };
        if name.text == LEN {
            return len_ty(*n);
        }
        let near: Vec<String> = crate::nearest::closest(name.text, [LEN].into_iter())
            .into_iter()
            .map(|m| format!("{written}.{m}"))
            .collect();
        let qualified = format!("{written}.{}", name.text);
        let (start, end) = (name.token.start, name.token.end());
        self.report_unknown(&qualified, &near.join(", "), start, end);
        Ty::Unknown
    }
}
