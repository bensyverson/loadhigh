//! How a template hole shows, from its type and format: the one
//! classification the lowering numbers its glyphs by (ldh-lower
//! text_store.rs ▸ `shape_of`, glyphs.rs ▸ `number`) and the save glyph
//! list reads ([`crate::sav::save_glyphs`]), so a host's list holds what
//! the build numbers and no more.

use ldh_tables::Scalar;

use super::{FixedShow, HOLE_GLYPHS};
use crate::ast::{self, Type};

/// The members of `dir`, by tag (ldh-ir's printer's order).
pub const DIR_NAMES: [&str; 4] = ["up", "down", "left", "right"];

/// How a hole shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoleShape {
    U8,
    U16 {
        width: u8,
    },
    /// A byte's name: the member or row at that index.
    Names(Vec<String>),
    Text,
    /// A fixed-point value of `bytes` bytes (2 an `fx`, 3 a `px`).
    Fixed {
        bytes: u8,
        show: FixedShow,
    },
    /// An integer shown by a format a `U8` or a `U16` does not take, or
    /// of a type they are not (a `u32`, a signed one).
    Int {
        ty: Scalar,
        show: FixedShow,
    },
}

/// A bool's names, by value.
const BOOL_NAMES: [&str; 2] = ["false", "true"];

/// The names a value of `ty` shows as, by value (None for a row written
/// with no name): `bool`, an enum, `dir` and a table's rows; None for a
/// type shown otherwise.
pub fn named_members(p: &ast::Program, ty: &Type) -> Option<Vec<Option<String>>> {
    let some = |ns: &[&str]| Some(ns.iter().map(|n| Some((*n).to_owned())).collect());
    match ty {
        Type::Scalar(Scalar::Bool) => some(&BOOL_NAMES),
        Type::Enum(id) => Some(
            p.enums[id.index()]
                .members
                .iter()
                .cloned()
                .map(Some)
                .collect(),
        ),
        Type::Dir => some(&DIR_NAMES),
        Type::Row(t, _) => Some(
            p.tables[t.index()]
                .rows
                .iter()
                .map(|r| r.name.clone())
                .collect(),
        ),
        _ => None,
    }
}

/// How a fixed-point hole's format shows it (03 ▸ Templates ▸ Formats;
/// question 789): none, `+`, `.N`, `0W` or `W`; None for another (the
/// checker refuses it, D-HOLE-FORMAT).
pub fn fixed_show(format: Option<&str>) -> Option<FixedShow> {
    let digits = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u8>().ok())
            .flatten()
    };
    Some(match format {
        None => FixedShow::Bare,
        Some("+") => FixedShow::Plus,
        Some(f) => match (f.strip_prefix('.'), f.strip_prefix('0')) {
            (Some(n), _) => {
                FixedShow::Places(digits(n).filter(|&n| u32::from(n) <= ldh_tables::MAX_DECIMALS)?)
            }
            (None, Some(w)) if !w.is_empty() => FixedShow::Zero(digits(w)?),
            _ => FixedShow::Width(digits(f)?),
        },
    })
}

/// How an integer hole's format shows it: [`fixed_show`]'s but `.N`.
pub fn int_show(format: Option<&str>) -> Option<FixedShow> {
    fixed_show(format).filter(|s| !matches!(s, FixedShow::Places(_)))
}

/// Why a hole has no shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoleRefusal {
    /// What is wrong, in a sentence.
    Why(String),
    /// Its type is not one a hole shows.
    OtherType,
}

impl From<&str> for HoleRefusal {
    fn from(s: &str) -> Self {
        HoleRefusal::Why(s.into())
    }
}

/// How a hole of type `ty` shows with `format`, or what is refused.
pub fn hole_shape(
    p: &ast::Program,
    ty: &Type,
    format: Option<&str>,
) -> Result<HoleShape, HoleRefusal> {
    if let Type::Scalar(s @ (Scalar::Fx | Scalar::Px)) = ty {
        let show = fixed_show(format).ok_or("a fixed-point hole's format it does not know")?;
        let bytes = if *s == Scalar::Fx { 2 } else { 3 };
        return Ok(HoleShape::Fixed { bytes, show });
    }
    let show = int_show(format)
        .ok_or("a text hole with a format other than a width, a zero-padded width or `+`")?;
    let width = match show {
        FixedShow::Bare => None,
        FixedShow::Width(w) => Some(w),
        _ => Some(0),
    };
    let plain = matches!(show, FixedShow::Bare | FixedShow::Width(_));
    let int = |ty: Scalar| match ty {
        Scalar::U8 | Scalar::U16 if plain => match (ty, width) {
            (Scalar::U8, None) => HoleShape::U8,
            (_, w) => HoleShape::U16 {
                width: w.unwrap_or(0),
            },
        },
        _ => HoleShape::Int { ty, show },
    };
    let names = |ns: Vec<Option<String>>| -> Result<HoleShape, HoleRefusal> {
        if format.is_some() {
            return Err("a format on a hole showing a name".into());
        }
        ns.into_iter()
            .collect::<Option<Vec<_>>>()
            .map(HoleShape::Names)
            .ok_or_else(|| "a hole of a row written with no name".into())
    };
    match ty {
        Type::Text if format.is_none() => Ok(HoleShape::Text),
        Type::Scalar(s) if s.integer() => Ok(int(*s)),
        Type::Index(_, w) => Ok(int(w.scalar())),
        Type::Row(_, w) if *w != ast::IndexWidth::U8 => Err(HoleRefusal::OtherType),
        Type::Scalar(Scalar::Bool) | Type::Enum(_) | Type::Dir | Type::Row(..) => {
            names(named_members(p, ty).unwrap_or_default())
        }
        _ => Err(HoleRefusal::OtherType),
    }
}

impl HoleShape {
    /// The glyphs the hole writes, which no literal need spell: a name's
    /// letters, a `u8`'s digits, a `u16`'s and its width's blank, any other
    /// number's [`HOLE_GLYPHS`].
    pub fn glyphs(&self) -> Vec<char> {
        match self {
            HoleShape::U8 => ('0'..='9').collect(),
            HoleShape::U16 { width } => ('0'..='9').chain((*width > 0).then_some(' ')).collect(),
            HoleShape::Names(ns) => ns.iter().flat_map(|n| n.chars()).collect(),
            HoleShape::Text => Vec::new(),
            HoleShape::Fixed { .. } | HoleShape::Int { .. } => HOLE_GLYPHS.to_vec(),
        }
    }
}
