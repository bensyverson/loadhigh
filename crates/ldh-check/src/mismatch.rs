//! D-TYPE-MISMATCH (rulings ▸ Twenty-fourth round 3; 08): a value of one
//! kind of type where another is expected, in an assignment or an argument.
//! Numbers among themselves are D-NARROWING's and D-MIXED-WIDTH's, and an
//! optional where a reference is wanted is D-OPTIONAL-UNCHECKED's (the flow
//! walk's for a name, optional_escapes.rs ▸ optional_reference_escapes for a
//! pool subscript or a chain), so neither is a mismatch here; an Unknown
//! side never is (03 ▸ Inference, rule 4). The
//! fix is attached only where `as` keeps every value (08 ▸ Style guide 5).

use crate::ty::IntTy;

/// D-TYPE-MISMATCH's remedy for fixed-point literal `lit` where integer
/// type `t` is expected: an integer, naming the one `lit` rounds to where
/// `lit` is a single literal, or where `t` cannot hold that one, the
/// nearest it holds (review rv37 F10: `255.5` in a `u8` rounded to 256).
pub(crate) fn literal_remedy(lit: &str, t: IntTy) -> String {
    match crate::write::rounded_integer(lit) {
        Some(n) if (t.min()..=t.max()).contains(&n) => {
            format!("write an integer: {lit} rounds to {n}")
        }
        Some(n) => format!(
            "write an integer {t} holds: {lit} rounds to {n}, beyond {t}; the nearest is {}",
            n.clamp(t.min(), t.max())
        ),
        None => "write an integer".to_owned(),
    }
}
