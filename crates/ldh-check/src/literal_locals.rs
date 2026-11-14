//! A local from a bare literal (03 ▸ Inference; rulings ▸ Eighty-first
//! round 2): a `let` or `var` with no written type whose initializer is
//! literal-only takes its literal's own type at its declaration, the
//! smallest type holding it: `u8` for `0`, `i8` for `-1`, `u16` for `300`,
//! `fx` or `px` for a fixed-point literal. `rand` on two bare literals
//! with no expected type is typed the same way (rulings ▸ Thirty-third
//! round 2). No later line widens it: a write is held to that type as one
//! to a typed local is, and the elaborator reports what does not fit
//! (D-LITERAL-RANGE, D-NARROWING; core_lang/elab/infer_locals.rs).

use crate::ty::{IntTy, Ty};

/// The smallest integer type holding `min..=max`, unsigned when `min` is
/// not negative, `u8` or `i8` first (04 §6: a literal operand takes the
/// smallest type holding both sides).
pub(crate) fn int_holding(min: i64, max: i64) -> Option<Ty> {
    let widths = if min >= 0 {
        [IntTy::U8, IntTy::U16, IntTy::U32]
    } else {
        [IntTy::I8, IntTy::I16, IntTy::I32]
    };
    widths
        .into_iter()
        .find(|t| t.holds(min) && t.holds(max))
        .map(Ty::Int)
}
