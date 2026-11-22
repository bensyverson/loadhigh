//! The built-in wait forms that are not calls: `await say t` and `await
//! menu …` (04 §8, §9). `say` shows a text and a menu's items are texts
//! (03 ▸ Templates: a text is shown by `say`, `text … at` and `menu`
//! items); a menu's one result type is the built-in union `Choice`; and
//! `menu targets arr` needs an array of records with `name: text` and
//! `hp: u8` (D-TARGETS-SHAPE).

use crate::ty::{IntTy, Ty};

/// The fields `menu targets` reads, with their types (04 §9).
const TARGET_FIELDS: [(&str, Ty); 2] = [("name", Ty::Text), ("hp", Ty::Int(IntTy::U8))];

/// Each field `menu targets` reads that the records of `list` lack, with
/// its type, and the record's name (D-TARGETS-SHAPE, reported by the
/// elaborator: elab/moved_forms.rs). A list that is not an array of
/// records is None here; the elaborator names what it is instead.
pub(crate) fn missing_target_fields<'r>(
    list: &'r Ty,
    syms: &crate::symbols::Symbols<'_>,
) -> Option<(&'r str, Vec<(&'static str, String)>)> {
    let Ty::Array(elem, _) = list else {
        return None;
    };
    let Ty::Record(record) = &**elem else {
        return None;
    };
    let fields = syms.records.get(record.as_str())?;
    let missing = TARGET_FIELDS
        .iter()
        .filter(|(name, ty)| !fields.iter().any(|f| f.name == *name && f.ty == *ty))
        .map(|(name, ty)| (*name, ty.to_string()))
        .collect();
    Some((record, missing))
}
