//! The types of design part 03, and the arithmetic result rules of 04 §6,
//! whose common types ldh-tables owns (table_types.rs).

use std::fmt;

use crate::table_types::common;
pub(crate) use crate::vector_arith::{component, scaled};
use crate::vector_arith::{is_scalar, is_vector, scale_error, vector_scale, vector_sum};

/// An integer type: width and sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntTy {
    pub signed: bool,
    pub bits: u8,
}

impl IntTy {
    pub const U8: IntTy = IntTy::new(false, 8);
    pub const I8: IntTy = IntTy::new(true, 8);
    pub const U16: IntTy = IntTy::new(false, 16);
    pub const I16: IntTy = IntTy::new(true, 16);
    pub const U32: IntTy = IntTy::new(false, 32);
    pub const I32: IntTy = IntTy::new(true, 32);

    pub const fn new(signed: bool, bits: u8) -> Self {
        IntTy { signed, bits }
    }

    pub fn min(self) -> i64 {
        if self.signed {
            -(1i64 << (self.bits - 1))
        } else {
            0
        }
    }

    pub fn max(self) -> i64 {
        if self.signed {
            (1i64 << (self.bits - 1)) - 1
        } else {
            (1i64 << self.bits) - 1
        }
    }

    pub fn holds(self, v: i64) -> bool {
        self.min() <= v && v <= self.max()
    }

    /// Every value of `self` is a value of `to`.
    pub fn fits_in(self, to: IntTy) -> bool {
        to.min() <= self.min() && self.max() <= to.max()
    }
}

impl fmt::Display for IntTy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", if self.signed { 'i' } else { 'u' }, self.bits)
    }
}

/// The asset handle types (03 ▸ Asset handles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Sprite,
    Tiles,
    Palette,
    Sfx,
    Song,
    Map,
    Picture,
    Font,
    /// `canvas pad 128x96` (03 ▸ A canvas): the handle to its pixels.
    Canvas,
}

impl AssetKind {
    pub fn of_word(word: &str) -> Option<AssetKind> {
        Some(match word {
            "sprite" => AssetKind::Sprite,
            "tiles" => AssetKind::Tiles,
            "palette" => AssetKind::Palette,
            "sfx" => AssetKind::Sfx,
            "song" => AssetKind::Song,
            "map" => AssetKind::Map,
            "picture" => AssetKind::Picture,
            "font" => AssetKind::Font,
            "canvas" => AssetKind::Canvas,
            _ => return None,
        })
    }
}

/// A type. Declarations are named by their name; the program's symbols
/// hold what each declares. `Unknown` is the type of anything the checker
/// cannot type (an error already reported, or a construct this part does not
/// type yet): it unifies with every type, so it never causes a diagnostic
/// (08 ▸ Style guide 3).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Unknown,
    /// No value: a proc without a return type.
    Unit,
    Bool,
    Int(IntTy),
    /// An integer literal not yet given a type by its context, with its value.
    IntLit(i64),
    /// A fixed-point literal not yet given a type: `fx` unless the context
    /// asks for `px`.
    FixedLit,
    /// A tuple where a type other than `v2` or `vel2` is expected (03 ▸
    /// Composite types: a tuple is only one of those two, or a pattern), so
    /// that place can name it in its mismatch. Nothing else is this type.
    Tuple,
    Fx,
    Px,
    V2,
    Vel2,
    Text,
    Asset(AssetKind),
    Enum(String),
    Union(String),
    Record(String),
    /// A reference to a live actor of this kind.
    Kind(String),
    /// A reference to an actor conforming to this protocol.
    Protocol(String),
    Optional(Box<Ty>),
    /// An array and its length; None where the checker does not know the
    /// length (a pool's or a protocol's live actors, a written length
    /// beyond `u32`), which no length is compared with.
    Array(Box<Ty>, Option<u32>),
    Ring(Box<Ty>, u32),
    /// A tile kind of the named tileset, `level_tiles.Tile` (03 ▸ Asset
    /// handles): comparable with its own tileset's kinds only.
    Tile(String),
    /// A handle of only the named tileset's maps, `ts.Map` (map_types.rs).
    Map(String),
    /// The typed index of the named array of records, `foes.Index` (03 ▸
    /// Arrays): an integer known to be below the array's length, a `u8` for
    /// up to 256 elements and a `u16` past that (rulings ▸ Forty-fifth
    /// round 2; array_types.rs ▸ index_int), carried beside the name.
    /// Arithmetic and every number rule read it as that integer
    /// ([`Ty::numeric`]).
    Index(String, IntTy),
    /// A row of the named table, `foe_kinds.Row` (03 ▸ Tables: the row
    /// names are an implicit enum; rulings ▸ Forty-eighth round 21):
    /// comparable with its own table's rows, reading the row record's
    /// fields, and an integer to every number rule as an index is, a `u8`
    /// for up to 256 rows and a `u16` past that.
    Row(String, IntTy),
    /// A frame of the named sprite (03 ▸ Asset handles: frames are values
    /// typed by their asset), which no annotation names.
    Frame(String),
    /// An animation of the named sprite (rulings ▸ Forty-third round 1),
    /// which no annotation names.
    Anim(String),
}

impl Ty {
    pub fn is_known(&self) -> bool {
        *self != Ty::Unknown
    }

    /// The type as a number rule reads it: a typed index is its integer.
    pub fn numeric(&self) -> &Ty {
        const U8: Ty = Ty::Int(IntTy::U8);
        const U16: Ty = Ty::Int(IntTy::U16);
        match self {
            Ty::Index(_, int) | Ty::Row(_, int) if *int == IntTy::U16 => &U16,
            Ty::Index(..) | Ty::Row(..) => &U8,
            t => t,
        }
    }

    /// The type a literal takes with no context: `u8` or `fx` (03 ▸ Numbers).
    pub fn defaulted(self) -> Ty {
        match self {
            Ty::IntLit(v) if IntTy::U8.holds(v) => Ty::Int(IntTy::U8),
            Ty::IntLit(v) if IntTy::I16.holds(v) => Ty::Int(IntTy::I16),
            Ty::IntLit(_) => Ty::Int(IntTy::I32),
            Ty::FixedLit => Ty::Fx,
            t => t,
        }
    }

    /// The type as an annotation spells it (`u16`, `K?`, `ring<u8, 4>`);
    /// None for a type the source cannot name: Unknown, no value, or a
    /// literal's type not yet given by a context, or a sprite's frame or
    /// animation, which no written type names.
    pub fn annotation(&self) -> Option<String> {
        match self {
            Ty::Unknown
            | Ty::Unit
            | Ty::IntLit(_)
            | Ty::FixedLit
            | Ty::Tuple
            | Ty::Frame(_)
            | Ty::Anim(_)
            | Ty::Array(_, None) => None,
            Ty::Optional(t) | Ty::Array(t, _) | Ty::Ring(t, _) => {
                t.annotation().map(|_| self.to_string())
            }
            _ => Some(self.to_string()),
        }
    }

    /// An actor reference, of a kind or a protocol, optional or not.
    pub fn is_actor_ref(&self) -> bool {
        match self {
            Ty::Kind(_) | Ty::Protocol(_) => true,
            Ty::Optional(t) => t.is_actor_ref(),
            _ => false,
        }
    }

    /// A value type: copied, so a write through a read-only binding of one
    /// is a write to the binding.
    pub fn is_value(&self) -> bool {
        matches!(
            self,
            Ty::Record(_) | Ty::Array(..) | Ty::Ring(..) | Ty::V2 | Ty::Vel2 | Ty::Union(_)
        ) || matches!(
            self,
            Ty::Int(_)
                | Ty::Fx
                | Ty::Px
                | Ty::Bool
                | Ty::Enum(_)
                | Ty::Tile(_)
                | Ty::Index(..)
                | Ty::Row(..)
        )
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Unknown => write!(f, "?"),
            Ty::Unit => write!(f, "()"),
            Ty::Bool => write!(f, "bool"),
            Ty::Int(t) => write!(f, "{t}"),
            Ty::IntLit(v) => write!(f, "{v}"),
            Ty::FixedLit | Ty::Fx => write!(f, "fx"),
            Ty::Tuple => write!(f, "a tuple"),
            Ty::Px => write!(f, "px"),
            Ty::V2 => write!(f, "v2"),
            Ty::Vel2 => write!(f, "vel2"),
            Ty::Text => write!(f, "text"),
            Ty::Asset(k) => write!(f, "{}", format!("{k:?}").to_lowercase()),
            Ty::Enum(n) | Ty::Union(n) | Ty::Record(n) | Ty::Kind(n) | Ty::Protocol(n) => {
                write!(f, "{n}")
            }
            Ty::Optional(t) => write!(f, "{t}?"),
            Ty::Array(..) => {
                // As written: the element, then each size outermost first
                // (rulings ▸ Forty-fifth round 1), `u8[2][90]`.
                let mut sizes = String::new();
                let mut elem = self;
                while let Ty::Array(t, n) = elem {
                    match n {
                        Some(n) => sizes.push_str(&format!("[{n}]")),
                        None => sizes.push_str("[?]"),
                    }
                    elem = t;
                }
                write!(f, "{elem}{sizes}")
            }
            Ty::Ring(t, n) => write!(f, "ring<{t}, {n}>"),
            Ty::Tile(set) => write!(f, "{set}.Tile"),
            Ty::Map(set) => write!(f, "{set}.Map"),
            Ty::Index(arr, _) => write!(f, "{arr}.Index"),
            Ty::Row(table, _) => write!(f, "{table}.Row"),
            Ty::Frame(sprite) => write!(f, "frame of {sprite}"),
            Ty::Anim(sprite) => write!(f, "animation of {sprite}"),
        }
    }
}

/// The binary arithmetic operators whose result type 04 §6 defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arith {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    /// `+|`, `-|`: saturating, in the operands' one type.
    Saturating,
    /// A comparison, `< <= > >= == !=`: two integer types compare by exact
    /// value, an integer against fixed point is mixed (rulings ▸
    /// Fifty-second round 4 (5)). Its type is `bool`, which the caller gives.
    Compare,
}

/// Why an arithmetic expression has no type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArithError {
    /// Two different numeric types meet (D-MIXED-TYPES; rulings ▸
    /// Fifty-second round 2 and 4 (2)): the left operand's type and the
    /// right's, as written (a vector or a literal included).
    Mixed { a: Ty, b: Ty },
    /// An integer literal its typed integer partner does not hold
    /// (D-LITERAL-RANGE): no operation widens (04 §6, the literal row).
    LiteralRange { value: i64, ty: IntTy, left: bool },
    /// An integer literal its fixed-point partner (`fx` or `px`) does not
    /// hold (D-LITERAL-RANGE; 04 §6, the literal row, Revision 87).
    FixedLiteralRange { value: i64, ty: Ty, left: bool },
    /// A vector beside an operand the operator does not take with it
    /// (D-TYPE-MISMATCH; 04 §6: a vector takes `*` and `/` by a scalar,
    /// and `+`, `-` and a comparison with a vector): a scalar beside a
    /// vector under any other operator, or two vectors under `*` or `/`.
    /// `left` is whether the operand refused is the left one, `want` what
    /// it should be (None: a number) and `got` its type.
    VectorOperand {
        left: bool,
        want: Option<Ty>,
        got: Ty,
    },
    /// Two integer literals whose exact result is past 64 bits, which the
    /// checker does not hold (D-LITERAL-RANGE).
    LiteralOverflow,
    /// Two integer literals saturating with no 32-bit type holding both
    /// (D-LITERAL-RANGE; review rv32 F3: it was Unknown, and the
    /// interpreter stopped the accepted program).
    SaturatingRange,
}

/// The exact value of `x op y` on two integer literals, where 04 §6 defines
/// it without a type: `/` truncates toward zero and `%` takes the
/// dividend's sign. None where it does not (a saturating operator, whose
/// bound is a type's, which [`arith`] gives), on division by zero, and on
/// overflow of the fold itself.
pub(crate) fn fold(op: Arith, x: i64, y: i64) -> Option<i64> {
    match op {
        Arith::Add => x.checked_add(y),
        Arith::Sub => x.checked_sub(y),
        Arith::Mul => x.checked_mul(y),
        Arith::Div => x.checked_div(y),
        // Exactly 0, where `i64::MIN % -1` overflows the machine's remainder.
        Arith::Rem if y == -1 => Some(0),
        Arith::Rem => x.checked_rem(y),
        Arith::BitAnd => Some(x & y),
        Arith::BitOr => Some(x | y),
        Arith::BitXor => Some(x ^ y),
        Arith::Saturating | Arith::Compare => None,
    }
}

/// The type of `a << b` (`left`) or `a >> b`: the left operand's (04 §6 ▸
/// Shifts). Two integer literals fold exactly; a literal shifted by a
/// typed count has no type until it is written (rulings ▸ Fifty-first round
/// 7; literal_shift.rs refuses it), so it is Unknown.
pub fn shift(left: bool, a: &Ty, b: &Ty) -> Ty {
    match (a.numeric(), b.numeric()) {
        (Ty::IntLit(x), Ty::IntLit(n)) => {
            let Ok(n) = u32::try_from(*n) else {
                return Ty::Unknown;
            };
            let v = if left {
                2i64.checked_pow(n).and_then(|p| x.checked_mul(p))
            } else {
                Some(x.checked_shr(n).unwrap_or(if *x < 0 { -1 } else { 0 }))
            };
            v.map_or(Ty::Unknown, Ty::IntLit)
        }
        (Ty::IntLit(_), _) => Ty::Unknown,
        (a, _) => a.clone(),
    }
}

/// The result type of `a op b` (04 §6 ▸ Result types, the hard line:
/// two numbers that meet are one type, and the result is that type).
/// Unknown when either side is unknown or the combination is not one the
/// table types here. A typed index takes part as the integer it is, so
/// arithmetic on one yields a plain `u8` or `u16` (03 ▸ Arrays). A
/// comparison ([`Arith::Compare`]) gives `bool` for two integers of any
/// types, and its literal's range is the comparison's own check.
pub fn arith(op: Arith, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    use Ty::*;
    let mixed = || ArithError::Mixed {
        a: a.numeric().clone(),
        b: b.numeric().clone(),
    };
    // A `Dir` under `+` or `-` is a unit `v2`, so `pos + d` is a `v2` by
    // the `v2` row and `d + 1` is a vector beside a scalar (rulings ▸
    // Fifty-third round 1, question 407 (a); review rv36 F4); so is one
    // under `+% -% +| -|`, and `pos +| d` is a `v2` clamped per component
    // (Fifty-third round 5; review rv40 S1).
    let unit = |t: &Ty| matches!(t, Enum(e) if e == "Dir");
    let sums = matches!(op, Arith::Add | Arith::Sub | Arith::Saturating);
    if sums && (unit(a) || unit(b)) {
        let as_v2 = |t: &Ty| if unit(t) { V2 } else { t.clone() };
        return arith(op, &as_v2(a), &as_v2(b));
    }
    if op == Arith::Compare {
        return match (a.numeric(), b.numeric()) {
            (Unknown, _) | (_, Unknown) => Ok(Unknown),
            (Int(_) | IntLit(_), Int(_) | IntLit(_)) => Ok(Bool),
            // A literal beside fixed point is the comparison's own check
            // too (literal_fit.rs ▸ compared_literal).
            (x, y) => match arith(Arith::Add, x, y) {
                Err(ArithError::FixedLiteralRange { .. }) => Ok(Bool),
                r => r.map(|_| Bool),
            },
        };
    }
    Ok(match (a.numeric(), b.numeric()) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (IntLit(x), IntLit(y)) => match fold(op, *x, *y) {
            Some(v) => IntLit(v),
            // Division by zero is the interpreter's to stop at (04 §6).
            None if matches!(op, Arith::Div | Arith::Rem) && *y == 0 => Unknown,
            // Saturating in the smallest type both literals fit, the type
            // an untyped local of them takes (rulings ▸ Fifty-first round
            // 9; 03 ▸ Inference); refused past 32 bits.
            None if op == Arith::Saturating => {
                return crate::literal_locals::int_holding((*x).min(*y), (*x).max(*y))
                    .ok_or(ArithError::SaturatingRange);
            }
            None => return Err(ArithError::LiteralOverflow),
        },
        // An integer literal takes the other side's type, which must hold
        // it: no operation widens.
        (IntLit(v), Int(t)) | (Int(t), IntLit(v)) => {
            if !t.holds(*v) {
                let left = matches!(a.numeric(), IntLit(_));
                return Err(ArithError::LiteralRange {
                    value: *v,
                    ty: *t,
                    left,
                });
            }
            return common(op, &Int(*t), &Int(*t));
        }
        // A literal beside a fixed-point operand is that operand's type,
        // which must hold it, as beside an integer (04 §6, Revision 87).
        (IntLit(v), f @ (Fx | Px)) | (f @ (Fx | Px), IntLit(v)) => {
            if crate::write::holds_int(f, *v) == Some(false) {
                return Err(ArithError::FixedLiteralRange {
                    value: *v,
                    ty: f.clone(),
                    left: matches!(a.numeric(), IntLit(_)),
                });
            }
            return common(op, f, f);
        }
        (FixedLit, f @ (Fx | Px)) | (f @ (Fx | Px), FixedLit) => {
            return common(op, f, f);
        }
        (FixedLit, FixedLit) => FixedLit,
        (IntLit(_), FixedLit) | (FixedLit, IntLit(_)) => FixedLit,
        // A fixed-point literal cannot become an integer.
        (Int(_), FixedLit) | (FixedLit, Int(_)) => return Err(mixed()),
        // Under `+| -|` too (04 Revision 88; review rv40 S1).
        (x, y) if is_vector(x) && is_vector(y) && sums => {
            return vector_sum(op, x, y).map_err(|_| mixed());
        }
        (v, s) if matches!(op, Arith::Mul | Arith::Div) && scaled(v) && is_scalar(s) => {
            return vector_scale(op, v, s).map_err(|e| scale_error(e, false, mixed));
        }
        (s, v) if op == Arith::Mul && scaled(v) && is_scalar(s) => {
            return vector_scale(op, v, s).map_err(|e| scale_error(e, true, mixed));
        }
        (x, y) if (is_vector(x) && is_scalar(y)) || (is_scalar(x) && is_vector(y)) => {
            let (s, v) = if is_scalar(x) { (x, y) } else { (y, x) };
            return Err(ArithError::VectorOperand {
                left: is_scalar(x),
                want: Some(v.clone()),
                got: s.clone(),
            });
        }
        (x, y) if matches!(op, Arith::Mul | Arith::Div) && scaled(x) && scaled(y) => {
            return Err(ArithError::VectorOperand {
                left: false,
                want: None,
                got: y.clone(),
            });
        }
        (x, y) => return common(op, x, y),
    })
}

#[cfg(test)]
mod tests {
    use super::Ty;

    #[test]
    fn a_frame_or_an_animation_has_no_annotation() {
        for t in [Ty::Frame("hero".into()), Ty::Anim("hero".into())] {
            assert_eq!(t.annotation(), None, "{t}");
            assert_eq!(Ty::Optional(Box::new(t.clone())).annotation(), None, "{t}");
            assert_eq!(
                Ty::Array(Box::new(t.clone()), Some(2)).annotation(),
                None,
                "{t}"
            );
        }
    }
}
