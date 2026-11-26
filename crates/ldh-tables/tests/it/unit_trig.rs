use ldh_tables::*;
use std::f64::consts::PI;

#[test]
fn sin_is_the_designs_256_table() {
    for i in 0..=255u8 {
        let e = SIN.at(i).raw() as i32;
        let want = (256.0 * (2.0 * PI * f64::from(i) / 256.0).sin()).round();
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

#[test]
fn rotated_turns_by_a_byte_angle_and_wraps_its_sums() {
    let v = |raw: i64| Value::new(raw, Scalar::Fx);
    // A quarter turn takes (1, 0) to (0, 1): y grows downward.
    let (x, y) = rotated(&SIN, v(256), v(0), 64);
    assert_eq!((x.raw(), y.raw()), (0, 256));
    // No turn is the identity; a half turn negates.
    assert_eq!(rotated(&SIN, v(300), v(-77), 0), (v(300), v(-77)));
    let (x, y) = rotated(&SIN, v(256), v(0), 128);
    assert_eq!((x.raw(), y.raw()), (-256, 0));
}

#[test]
fn angle_of_reads_the_raw_fx_bytes_and_whole_offset_floors() {
    let fx = |raw: i64| Value::new(raw, Scalar::Fx);
    assert_eq!(angle_of(fx(0), fx(0)), 0);
    assert_eq!(angle_of(fx(512), fx(512)), 32);
    assert_eq!(angle_of(fx(-512), fx(0)), 128);
    let px = |raw: i64| Value::new(raw, Scalar::Px);
    // 10.0 - 9.5 is half a pixel: its floor is 0.
    assert_eq!(whole_offset(px(10 * 256), px(9 * 256 + 128)), 0);
    assert_eq!(whole_offset(px(9 * 256 + 128), px(10 * 256)), -1);
}
