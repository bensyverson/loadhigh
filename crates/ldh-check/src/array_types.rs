//! Array types read as written (rulings ▸ Forty-fifth round, questions 172
//! and 173; 03 ▸ Arrays): a nested array type's sizes in the order its
//! indexes are written, and the width of an array's typed index.

use ldh_syntax::ast::{TypeRef, TypeShape};

use crate::symbols::{Symbols, TypeError};
use crate::ty::{IntTy, Ty};

/// The integer type of the typed index of an array of `len` records: a
/// `u8` up to 256 elements, a `u16` past that. The length is a constant, so
/// the width is chosen where the array is declared.
pub(crate) fn index_int(len: u32) -> IntTy {
    if len <= 256 { IntTy::U8 } else { IntTy::U16 }
}

impl<'a> Symbols<'a> {
    /// `T[a][b]…`, whose outermost node holds the last size written: the
    /// array of `a` arrays of `b`, so `u8[2][90]` is indexed `grid[i][j]`
    /// with `i < 2` and `j < 90`.
    pub(crate) fn array_type(
        &self,
        elem: TypeRef<'a>,
        len: Option<u32>,
    ) -> Result<Ty, TypeError<'a>> {
        // Each size, the last written first.
        let mut lens = vec![len];
        let mut base = elem;
        while let TypeShape::Array { elem, len } = base.shape() {
            lens.push(len);
            base = elem;
        }
        let mut ty = self.resolve_type(base)?;
        for len in lens {
            ty = Ty::Array(Box::new(ty), len);
        }
        Ok(ty)
    }
}
