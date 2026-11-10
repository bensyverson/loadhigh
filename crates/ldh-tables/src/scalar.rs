//! The scalar types of 04 ▸ 6 and a value's raw representation.

use std::fmt;
use std::str::FromStr;

/// A scalar type: its width, signedness and fraction bits (03 ▸ Numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scalar {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    /// Signed 8.8 fixed point.
    Fx,
    /// Signed 16.8 fixed point.
    Px,
    /// 0 or 1, one byte.
    Bool,
}

/// Every scalar type, in 04 ▸ 6's order.
pub const SCALARS: [Scalar; 9] = [
    Scalar::U8,
    Scalar::I8,
    Scalar::U16,
    Scalar::I16,
    Scalar::U32,
    Scalar::I32,
    Scalar::Fx,
    Scalar::Px,
    Scalar::Bool,
];

/// A name that is not a scalar type's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownScalar(pub String);

impl Scalar {
    /// The type's name as LoadHigh source spells it.
    pub const fn name(self) -> &'static str {
        match self {
            Scalar::U8 => "u8",
            Scalar::I8 => "i8",
            Scalar::U16 => "u16",
            Scalar::I16 => "i16",
            Scalar::U32 => "u32",
            Scalar::I32 => "i32",
            Scalar::Fx => "fx",
            Scalar::Px => "px",
            Scalar::Bool => "bool",
        }
    }

    /// Width in bits.
    pub const fn bits(self) -> u32 {
        match self {
            Scalar::U8 | Scalar::I8 | Scalar::Bool => 8,
            Scalar::U16 | Scalar::I16 | Scalar::Fx => 16,
            Scalar::Px => 24,
            Scalar::U32 | Scalar::I32 => 32,
        }
    }

    /// Width in bytes.
    pub const fn bytes(self) -> usize {
        (self.bits() / 8) as usize
    }

    pub const fn signed(self) -> bool {
        matches!(
            self,
            Scalar::I8 | Scalar::I16 | Scalar::I32 | Scalar::Fx | Scalar::Px
        )
    }

    /// Fraction bits: 8 for `fx` and `px`, 0 otherwise.
    pub const fn frac(self) -> u32 {
        match self {
            Scalar::Fx | Scalar::Px => 8,
            _ => 0,
        }
    }

    pub const fn fixed(self) -> bool {
        self.frac() > 0
    }

    /// An integer type: neither fixed point nor `bool`.
    pub const fn integer(self) -> bool {
        !self.fixed() && !matches!(self, Scalar::Bool)
    }

    /// Bits that carry the value: a `bool` stores one in its byte.
    const fn value_bits(self) -> u32 {
        match self {
            Scalar::Bool => 1,
            _ => self.bits(),
        }
    }

    /// The smallest raw value.
    pub const fn lo(self) -> i64 {
        if self.signed() {
            -(1 << (self.bits() - 1))
        } else {
            0
        }
    }

    /// The largest raw value.
    pub const fn hi(self) -> i64 {
        if self.signed() {
            (1 << (self.bits() - 1)) - 1
        } else {
            (1 << self.value_bits()) - 1
        }
    }

    /// The low bits of `n`, read signed if the type is signed: what every
    /// wrapping operation leaves (04 ▸ 6, ruling 3). A `bool` keeps one.
    pub const fn wrap(self, n: i128) -> i64 {
        let mask = (1i128 << self.value_bits()) - 1;
        let mut m = n & mask;
        if self.signed() && (m >> (self.bits() - 1)) != 0 {
            m -= 1i128 << self.bits();
        }
        m as i64
    }

    /// The raw value's two's-complement bytes at the type's width,
    /// little-endian, as the ROM stores it.
    pub fn to_le_bytes(self, raw: i64) -> Vec<u8> {
        (0..self.bytes()).map(|i| (raw >> (8 * i)) as u8).collect()
    }

    /// The raw value of `bytes` read little-endian at the type's width.
    /// None when `bytes` is not exactly that wide, or is a `bool` byte other
    /// than 0 or 1, which no executor writes.
    pub fn from_le_bytes(self, bytes: &[u8]) -> Option<i64> {
        if bytes.len() != self.bytes() {
            return None;
        }
        let n = bytes
            .iter()
            .rev()
            .fold(0i128, |acc, &b| (acc << 8) | i128::from(b));
        if self == Scalar::Bool && n > 1 {
            return None;
        }
        Some(self.wrap(n))
    }
}

impl fmt::Display for Scalar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Scalar {
    type Err = UnknownScalar;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        SCALARS
            .into_iter()
            .find(|t| t.name() == s)
            .ok_or_else(|| UnknownScalar(s.to_owned()))
    }
}

/// A raw value of a scalar type: the type's two's-complement bits, read
/// signed for a signed type (`fx` and `px` in 256ths).
///
/// Its fields are private, so every value is in its type's range:
///
/// ```compile_fail
/// let v = ldh_tables::Value { raw: i64::MAX, ty: ldh_tables::Scalar::U8 };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Value {
    raw: i64,
    ty: Scalar,
}

impl Value {
    /// `raw` wrapped to `ty`.
    pub const fn new(raw: i64, ty: Scalar) -> Self {
        Value {
            raw: ty.wrap(raw as i128),
            ty,
        }
    }

    /// `raw` wrapped to `ty`, from a wide intermediate.
    pub(crate) const fn new_wide(raw: i128, ty: Scalar) -> Self {
        Value {
            raw: ty.wrap(raw),
            ty,
        }
    }

    /// The raw bits, in the type's range.
    pub const fn raw(self) -> i64 {
        self.raw
    }

    pub const fn ty(self) -> Scalar {
        self.ty
    }

    pub const fn bool(b: bool) -> Self {
        Value {
            raw: b as i64,
            ty: Scalar::Bool,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_an_unknown_name_is_refused() {
        for t in SCALARS {
            assert_eq!(t.name().parse(), Ok(t));
        }
        assert_eq!("u64".parse::<Scalar>(), Err(UnknownScalar("u64".into())));
    }

    #[test]
    fn ranges_follow_width_and_sign() {
        assert_eq!((Scalar::U8.lo(), Scalar::U8.hi()), (0, 255));
        assert_eq!(
            (Scalar::Px.lo(), Scalar::Px.hi()),
            (-(1 << 23), (1 << 23) - 1)
        );
        assert_eq!((Scalar::U32.lo(), Scalar::U32.hi()), (0, u32::MAX as i64));
        // A bool is 0 or 1 in one byte; its range is its values, not its
        // byte's (was (0, 255), which let `Value::new(2, Bool)` stand).
        assert_eq!((Scalar::Bool.lo(), Scalar::Bool.hi()), (0, 1));
        assert_eq!(Scalar::Bool.bytes(), 1);
    }

    #[test]
    fn every_built_value_is_in_its_types_range() {
        for t in SCALARS {
            for raw in [i64::MIN, -1, 0, 2, 255, 256, i64::MAX] {
                let v = Value::new(raw, t);
                assert!((t.lo()..=t.hi()).contains(&v.raw()), "{raw} {t}");
                assert_eq!(v.ty(), t);
            }
        }
        // A bool keeps its low bit, as every other type keeps its low bits.
        assert_eq!(Value::new(2, Scalar::Bool), Value::bool(false));
        assert_eq!(Value::new(3, Scalar::Bool), Value::bool(true));
    }

    #[test]
    fn a_bool_byte_other_than_0_or_1_is_not_a_bool() {
        assert_eq!(Scalar::Bool.from_le_bytes(&[1]), Some(1));
        assert_eq!(Scalar::Bool.from_le_bytes(&[2]), None);
    }

    #[test]
    fn wrap_keeps_the_low_bits_read_by_sign() {
        assert_eq!(Scalar::I8.wrap(128), -128);
        assert_eq!(Scalar::U8.wrap(-1), 255);
        assert_eq!(Scalar::Px.wrap(1 << 23), -(1 << 23));
        assert_eq!(Scalar::U32.wrap(-1), u32::MAX as i64);
    }

    #[test]
    fn bytes_round_trip_at_the_type_width() {
        assert_eq!(Scalar::Px.to_le_bytes(-2176), vec![128, 247, 255]);
        assert_eq!(Scalar::Px.from_le_bytes(&[128, 247, 255]), Some(-2176));
        assert_eq!(Scalar::U16.from_le_bytes(&[1]), None);
        assert_eq!(Scalar::U32.from_le_bytes(&[255; 4]), Some(u32::MAX as i64));
    }
}
