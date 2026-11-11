//! The types of design part 03, and the arithmetic result rules of 04 §6.

use std::fmt;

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

    /// The next width up, keeping the sign; 32 bits stay (04 §6: they wrap).
    fn widened(self) -> IntTy {
        IntTy::new(self.signed, (self.bits * 2).min(32))
    }

    /// The common type of two integers (04 §6, the first two rows).
    fn common(a: IntTy, b: IntTy) -> IntTy {
        if a.signed == b.signed {
            return IntTy::new(a.signed, a.bits.max(b.bits));
        }
        let (min, max) = (a.min().min(b.min()), a.max().max(b.max()));
        if IntTy::I16.holds(min) && IntTy::I16.holds(max) {
            IntTy::I16
        } else {
            IntTy::I32
        }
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
    /// The typed index of the named array of records, `foes.Index` (03 ▸
    /// Arrays): an integer known to be below the array's length, a `u8` for
    /// up to 256 elements and a `u16` past that (rulings ▸ Forty-fifth
    /// round 2; array_types.rs ▸ index_int), carried beside the name.
    /// Arithmetic and every number rule read it as that integer
    /// ([`Ty::numeric`]).
    Index(String, IntTy),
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
            Ty::Index(_, int) if *int == IntTy::U16 => &U16,
            Ty::Index(..) => &U8,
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
            Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Bool | Ty::Enum(_) | Ty::Tile(_) | Ty::Index(..)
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
            Ty::Index(arr, _) => write!(f, "{arr}.Index"),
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
    /// `+|`, `-|`: saturating, in the common type.
    Saturating,
}

/// Why an arithmetic expression has no type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArithError {
    /// An integer too wide for the fixed-point operand (D-MIXED-WIDTH): the
    /// integer's type and the fixed-point type.
    MixedWidth { int: Ty, fixed: Ty },
}

fn int_with_fixed(int: IntTy, fixed: &Ty) -> Result<Ty, ArithError> {
    let ok = match fixed {
        // An `i8` converts exactly into fx; a `u8` of 128 or more does not.
        Ty::Fx => int == IntTy::I8,
        _ => int.fits_in(IntTy::I16),
    };
    if ok {
        Ok(fixed.clone())
    } else {
        Err(ArithError::MixedWidth {
            int: Ty::Int(int),
            fixed: fixed.clone(),
        })
    }
}

/// The exact value of `x op y` on two integer literals, where 04 §6 defines
/// it without the context's type: `/` truncates toward zero and `%` takes
/// the dividend's sign. None where it does not (a saturating operator,
/// whose bound is the context's type), on division by zero, and on
/// overflow of the fold itself.
fn fold(op: Arith, x: i64, y: i64) -> Option<i64> {
    match op {
        Arith::Add => x.checked_add(y),
        Arith::Sub => x.checked_sub(y),
        Arith::Mul => x.checked_mul(y),
        Arith::Div => x.checked_div(y),
        Arith::Rem => x.checked_rem(y),
        Arith::BitAnd => Some(x & y),
        Arith::BitOr => Some(x | y),
        Arith::BitXor => Some(x ^ y),
        Arith::Saturating => None,
    }
}

/// The type of `a << b` (`left`) or `a >> b`: the left operand's (04 §6 ▸
/// Shifts). Two integer literals fold exactly; a literal shifted by a
/// typed count takes its context's type, which is not known here, so it is
/// Unknown.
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

/// The result type of `a op b` (04 §6 ▸ Result types). Unknown when either
/// side is unknown or the combination is not one the table types here. A
/// typed index takes part as the integer it is, so arithmetic on one yields a
/// plain `u8` or `u16` (03 ▸ Arrays).
pub fn arith(op: Arith, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    use Ty::*;
    Ok(match (a.numeric(), b.numeric()) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (IntLit(x), IntLit(y)) => fold(op, *x, *y).map_or(Unknown, IntLit),
        // An integer literal takes the other side's type (or the smallest
        // signed type holding both when it does not fit).
        (IntLit(v), Int(t)) | (Int(t), IntLit(v)) => {
            let lit = if t.holds(*v) {
                *t
            } else if IntTy::I16.holds(*v) {
                IntTy::I16
            } else {
                IntTy::I32
            };
            return arith(op, &Int(*t), &Int(lit));
        }
        (Int(x), Int(y)) => {
            let both_unsigned = !x.signed && !y.signed;
            match op {
                Arith::Sub if both_unsigned => {
                    let w = x.bits.max(y.bits);
                    Int(IntTy::new(true, (w * 2).min(32)))
                }
                Arith::Mul => Int(IntTy::common(*x, *y).widened()),
                _ => Int(IntTy::common(*x, *y)),
            }
        }
        (IntLit(_) | FixedLit, f @ (Fx | Px)) | (f @ (Fx | Px), IntLit(_) | FixedLit) => f.clone(),
        (FixedLit, FixedLit) => FixedLit,
        (IntLit(_), FixedLit) | (FixedLit, IntLit(_)) => FixedLit,
        (Int(i), FixedLit) | (FixedLit, Int(i)) => int_with_fixed(*i, &Fx)?,
        (Int(i), f @ (Fx | Px)) | (f @ (Fx | Px), Int(i)) => int_with_fixed(*i, f)?,
        (Fx, Fx) => Fx,
        (Fx | Px, Fx | Px) => Px,
        _ => Unknown,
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
