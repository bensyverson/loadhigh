//! Which types a `saved` var may hold, and the bytes each takes in its
//! record (05 ▸ Save/SRAM; review rv165 F2): the one rule both executors
//! read, and a map handle's image.

use crate::ast::{AssetData, AssetId, AssetKind, Program, Type};

/// Why a `saved` var's type has no record in the format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaveable {
    /// A text, which has no layout on the ROM yet (question 772).
    Text,
    /// An actor reference, which D-SAVED-REFERENCE refuses.
    Reference,
    /// A ring, whose layout the interpreter does not hold.
    Ring,
    /// An asset handle other than a map's.
    Handle,
    /// A type no var holds (the menu's `Choice`, a pool, a refused tree's).
    NoValue,
}

impl Unsaveable {
    /// The refusal's words, naming what the var holds.
    pub const fn what(self) -> &'static str {
        match self {
            Unsaveable::Text => "a `saved` var holding text (05 ▸ Save/SRAM)",
            Unsaveable::Reference => "a `saved` var holding an actor reference (05 ▸ Save/SRAM)",
            Unsaveable::Ring => "a `saved` var holding a ring (05 ▸ Save/SRAM)",
            Unsaveable::Handle => {
                "a `saved` var holding an asset handle other than a map's (05 ▸ Save/SRAM)"
            }
            Unsaveable::NoValue => "a `saved` var of a type no var holds (05 ▸ Save/SRAM)",
        }
    }
}

/// The bytes a `saved` var of type `t` takes in its record: its layout
/// image (06 ▸ Data layout), each scalar its width, a `bool`, an enum, a
/// `Dir`, a tile kind, a frame, an animation (and an actor's optional
/// one) and a map handle 1, `v2` and `vel2` their two components, a record
/// its fields, an array its elements, a union its tag and its largest
/// payload; or why the format has no record for it. The one rule of what
/// a `saved` var may hold: the ROM refuses what this refuses
/// (ldh-lower saves.rs), the interpreter keeps it beside the image
/// (ldh-interp save.rs), and both write the bytes this counts.
pub fn image_len(p: &Program, t: &Type) -> Result<u16, Unsaveable> {
    let n = |bytes: usize| u16::try_from(bytes).map_err(|_| Unsaveable::NoValue);
    match t {
        Type::Scalar(s) => n(s.bytes()),
        Type::Enum(_)
        | Type::Dir
        | Type::Tile(_)
        | Type::Frame(_)
        | Type::Anim(_)
        | Type::Map(_)
        | Type::Asset(AssetKind::Map) => Ok(1),
        Type::Optional(inner) if matches!(**inner, Type::Anim(_)) => Ok(1),
        Type::Index(_, w) | Type::Row(_, w) => n(w.scalar().bytes()),
        Type::V2 => n(2 * ldh_tables::Scalar::Px.bytes()),
        Type::Vel2 => n(2 * ldh_tables::Scalar::Fx.bytes()),
        Type::Text => Err(Unsaveable::Text),
        Type::Kind(_) | Type::Protocol(_) => Err(Unsaveable::Reference),
        Type::Optional(inner) if matches!(**inner, Type::Kind(_) | Type::Protocol(_)) => {
            Err(Unsaveable::Reference)
        }
        Type::Ring(..) => Err(Unsaveable::Ring),
        Type::Asset(_) => Err(Unsaveable::Handle),
        Type::Array(elem, count) => {
            let one = image_len(p, elem)?;
            u16::try_from(*count)
                .ok()
                .and_then(|c| one.checked_mul(c))
                .ok_or(Unsaveable::NoValue)
        }
        Type::Record(id) => {
            let d = p.records.get(id.index()).ok_or(Unsaveable::NoValue)?;
            fields_len(p, d.fields.iter().map(|f| &f.ty))
        }
        Type::Union(id) => {
            let d = p.unions.get(id.index()).ok_or(Unsaveable::NoValue)?;
            let mut most = 0u16;
            for v in &d.variants {
                most = most.max(fields_len(p, v.fields.iter().map(|f| &f.ty))?);
            }
            most.checked_add(1).ok_or(Unsaveable::NoValue)
        }
        Type::Unit
        | Type::Choice
        | Type::TileProps
        | Type::Optional(_)
        | Type::Pool(_)
        | Type::ProtocolPool(_)
        | Type::Error => Err(Unsaveable::NoValue),
    }
}

/// The bytes of fields of types `tys`, one after another.
fn fields_len<'t>(p: &Program, tys: impl Iterator<Item = &'t Type>) -> Result<u16, Unsaveable> {
    let mut sum = 0u16;
    for t in tys {
        sum = sum
            .checked_add(image_len(p, t)?)
            .ok_or(Unsaveable::NoValue)?;
    }
    Ok(sum)
}

/// A map handle's image: map asset `a`'s place among the program's maps,
/// in declaration order (the ROM's handle, ldh-lower maps.rs); None for an
/// asset that is no map.
pub fn map_handle(p: &Program, a: AssetId) -> Option<usize> {
    let map = |d: &crate::ast::AssetDecl| matches!(d.data, AssetData::Map(_));
    map(p.assets.get(a.index())?).then(|| p.assets[..a.index()].iter().filter(|d| map(d)).count())
}

/// The map asset whose handle is `handle`; None past the program's maps.
pub fn handle_map(p: &Program, handle: usize) -> Option<AssetId> {
    (p.assets.iter().enumerate())
        .filter(|(_, d)| matches!(d.data, AssetData::Map(_)))
        .nth(handle)
        .map(|(i, _)| AssetId(i as u32))
}
