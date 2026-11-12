//! `sin`, `cos`, the byte-angle `atan2` and `aim` (04 ▸ 6), over 256-entry
//! tables written out here so that every platform reads the same numbers;
//! the tests recompute them.

use crate::arith::{ArithError, BinOp};
use crate::convert::convert;
use crate::one_type::binop;
use crate::scalar::{Scalar, Value};

/// A 256-entry sine table in `fx` raw (256ths), indexed by byte angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinTable([i16; 256]);

/// The design's table: `round(256·sin(2πi/256))`, read directly as `fx`
/// (04 ▸ 6; rulings ▸ Tenth round 2).
pub const SIN: SinTable = SinTable([
    0, 6, 13, 19, 25, 31, 38, 44, 50, 56, 62, 68, 74, 80, 86, 92, //
    98, 104, 109, 115, 121, 126, 132, 137, 142, 147, 152, 157, 162, 167, 172, 177, //
    181, 185, 190, 194, 198, 202, 206, 209, 213, 216, 220, 223, 226, 229, 231, 234, //
    237, 239, 241, 243, 245, 247, 248, 250, 251, 252, 253, 254, 255, 255, 256, 256, //
    256, 256, 256, 255, 255, 254, 253, 252, 251, 250, 248, 247, 245, 243, 241, 239, //
    237, 234, 231, 229, 226, 223, 220, 216, 213, 209, 206, 202, 198, 194, 190, 185, //
    181, 177, 172, 167, 162, 157, 152, 147, 142, 137, 132, 126, 121, 115, 109, 104, //
    98, 92, 86, 80, 74, 68, 62, 56, 50, 44, 38, 31, 25, 19, 13, 6, //
    0, -6, -13, -19, -25, -31, -38, -44, -50, -56, -62, -68, -74, -80, -86, -92, //
    -98, -104, -109, -115, -121, -126, -132, -137, -142, -147, -152, -157, -162, -167, -172,
    -177, //
    -181, -185, -190, -194, -198, -202, -206, -209, -213, -216, -220, -223, -226, -229, -231,
    -234, //
    -237, -239, -241, -243, -245, -247, -248, -250, -251, -252, -253, -254, -255, -255, -256,
    -256, //
    -256, -256, -256, -255, -255, -254, -253, -252, -251, -250, -248, -247, -245, -243, -241,
    -239, //
    -237, -234, -231, -229, -226, -223, -220, -216, -213, -209, -206, -202, -198, -194, -190,
    -185, //
    -181, -177, -172, -167, -162, -157, -152, -147, -142, -137, -132, -126, -121, -115, -109,
    -104, //
    -98, -92, -86, -80, -74, -68, -62, -56, -50, -44, -38, -31, -25, -19, -13, -6, //
]);

/// One octant of arctangent in byte angles: `ATAN[r] = round(atan(r/256) ·
/// 128/π)`, 0 to 32. 04 ▸ 6 keeps the draft's "an atan2 table of 256
/// entries"; this is the table S2's `rom/num` built and matched.
pub const ATAN: [u8; 256] = [
    0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, //
    3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 5, 5, 5, //
    5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, //
    8, 8, 8, 8, 8, 8, 8, 9, 9, 9, 9, 9, 9, 10, 10, 10, //
    10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12, //
    12, 12, 13, 13, 13, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 14, //
    15, 15, 15, 15, 15, 15, 15, 16, 16, 16, 16, 16, 16, 16, 17, 17, //
    17, 17, 17, 17, 17, 17, 18, 18, 18, 18, 18, 18, 18, 19, 19, 19, //
    19, 19, 19, 19, 19, 20, 20, 20, 20, 20, 20, 20, 20, 21, 21, 21, //
    21, 21, 21, 21, 21, 21, 22, 22, 22, 22, 22, 22, 22, 22, 23, 23, //
    23, 23, 23, 23, 23, 23, 23, 24, 24, 24, 24, 24, 24, 24, 24, 24, //
    25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 26, 26, 26, 26, 26, 26, //
    26, 26, 26, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 28, 28, 28, //
    28, 28, 28, 28, 28, 28, 28, 28, 29, 29, 29, 29, 29, 29, 29, 29, //
    29, 29, 29, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 31, 31, //
    31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 32, 32, 32, 32, 32, 32, //
];

/// `aim`'s result: the snapped byte angle and the velocity, in `fx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub angle: u8,
    pub vx: Value,
    pub vy: Value,
}

/// `aim`'s `dirs` is not a power of two from 1 to 256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadDirs(pub u16);

/// The byte angle of `sin(t, period)`: `(t · 256 / period) mod 256`, with
/// `t: u16` and `period: u8`, truncating.
pub fn sin_index(t: u16, period: u8) -> Result<u8, ArithError> {
    if period == 0 {
        return Err(ArithError::DivisionByZero);
    }
    Ok((u32::from(t) * 256 / u32::from(period)) as u8)
}

/// The byte angle of `(dx, dy)`, y down: 0 is +x, 64 is +y. The octant
/// method: the ratio `(min << 8) / max`, clipped to 255, through `ATAN`.
pub fn atan2_byte(dx: i16, dy: i16) -> u8 {
    let (ax, ay) = (i32::from(dx).abs(), i32::from(dy).abs());
    if ax == 0 && ay == 0 {
        return 0;
    }
    let ratio = |small: i32, big: i32| ATAN[((small << 8) / big).min(255) as usize] as i32;
    let mut a = if ay <= ax {
        ratio(ay, ax)
    } else {
        64 - ratio(ax, ay)
    };
    if dx < 0 {
        a = 128 - a;
    }
    if dy < 0 {
        a = -a;
    }
    a as u8
}

impl SinTable {
    pub const fn new(entries: [i16; 256]) -> Self {
        SinTable(entries)
    }

    /// The entry at a byte angle, as `fx`.
    pub fn at(&self, angle: u8) -> Value {
        Value::new(i64::from(self.0[usize::from(angle)]), Scalar::Fx)
    }

    /// `sin(t, period)`.
    pub fn sin(&self, t: u16, period: u8) -> Result<Value, ArithError> {
        Ok(self.at(sin_index(t, period)?))
    }

    /// `cos(t, period)`: the entry a quarter turn on.
    pub fn cos(&self, t: u16, period: u8) -> Result<Value, ArithError> {
        Ok(self.at(sin_index(t, period)?.wrapping_add(64)))
    }
}

/// `aim(from, to, speed, dirs)` with `(dx, dy) = to − from` in whole
/// pixels: the angle snapped to the nearest of `dirs` directions, and
/// `speed`, converted to `fx`, times its cosine and sine by the `fx × fx`
/// rule.
pub fn aim(table: &SinTable, dx: i16, dy: i16, speed: Value, dirs: u16) -> Result<Aim, BadDirs> {
    if !dirs.is_power_of_two() || dirs > 256 {
        return Err(BadDirs(dirs));
    }
    let step = 256 / u32::from(dirs);
    let angle = ((u32::from(atan2_byte(dx, dy)) + step / 2) & !(step - 1)) as u8;
    let speed = convert(speed, Scalar::Fx);
    let times = |v: Value| binop(BinOp::Mul, v, speed).expect("fx times fx is one type");
    Ok(Aim {
        angle,
        vx: times(table.at(angle.wrapping_add(64))),
        vy: times(table.at(angle)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn sin_is_the_designs_256_table() {
        for (i, &e) in SIN.0.iter().enumerate() {
            let want = (256.0 * (2.0 * PI * i as f64 / 256.0).sin()).round();
            assert_eq!(f64::from(e), want, "SIN[{i}]");
        }
    }

    #[test]
    fn atan_is_one_octant_in_byte_angles() {
        for (r, &e) in ATAN.iter().enumerate() {
            let want = ((r as f64 / 256.0).atan() * 128.0 / PI).round();
            assert_eq!(f64::from(e), want, "ATAN[{r}]");
        }
    }

    #[test]
    fn a_zero_period_is_division_by_zero() {
        assert_eq!(sin_index(5, 0), Err(ArithError::DivisionByZero));
        assert_eq!(SIN.sin(5, 0), Err(ArithError::DivisionByZero));
    }

    #[test]
    fn sin_and_cos_read_the_table_a_quarter_apart() {
        assert_eq!(sin_index(16, 64), Ok(64));
        assert_eq!(SIN.sin(16, 64), Ok(Value::new(256, Scalar::Fx)));
        assert_eq!(SIN.cos(16, 64), Ok(Value::new(0, Scalar::Fx)));
        assert_eq!(SIN.at(192), Value::new(-256, Scalar::Fx));
    }

    #[test]
    fn atan2_covers_every_quadrant() {
        assert_eq!(atan2_byte(0, 0), 0);
        assert_eq!(atan2_byte(10, 0), 0);
        assert_eq!(atan2_byte(0, 10), 64);
        assert_eq!(atan2_byte(-10, 0), 128);
        assert_eq!(atan2_byte(0, -10), 192);
        assert_eq!(atan2_byte(7, 7), 32);
        assert_eq!(atan2_byte(i16::MIN, i16::MIN), 160);
    }

    #[test]
    fn aim_snaps_to_dirs_and_refuses_a_bad_count() {
        let speed = Value::new(384, Scalar::Fx);
        let got = aim(&SIN, 0, 10, speed, 4).unwrap();
        assert_eq!((got.angle, got.vx.raw(), got.vy.raw()), (64, 0, 384));
        assert_eq!(aim(&SIN, 1, 1, speed, 0), Err(BadDirs(0)));
        assert_eq!(aim(&SIN, 1, 1, speed, 3), Err(BadDirs(3)));
        assert_eq!(aim(&SIN, 1, 1, speed, 512), Err(BadDirs(512)));
    }
}
