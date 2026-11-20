//! How a fixed-point value shows in a text hole (03 ▸ Templates ▸ Formats;
//! rulings ▸ Hundred-ninth round 2, question 789): bare, the shortest
//! decimal that reads back to the same value; with `.N`, N decimals
//! rounded half away from zero.

use ldh_tables::{MAX_DECIMALS, Scalar, fixed_literal, fixed_places, fixed_shortest};

/// The ruling's examples, and the sign rules: `-` for a negative value,
/// never `-0`.
#[test]
fn the_shortest_decimal_of_the_rulings_examples() {
    for (raw, shown) in [
        (26, "0.1"),
        (384, "1.5"),
        (1, "0.004"),
        (768, "3"),
        (0, "0"),
        (-128, "-0.5"),
        (-1, "-0.004"),
        (-768, "-3"),
        (255, "0.996"),
        (511, "1.996"),
        (64, "0.25"),
        (Scalar::Fx.lo(), "-128"),
        (Scalar::Fx.hi(), "127.996"),
        (Scalar::Px.lo(), "-32768"),
        (Scalar::Px.hi(), "32767.996"),
    ] {
        assert_eq!(fixed_shortest(raw), shown, "raw {raw}");
    }
}

/// 16/256 is 0.0625: at three decimals both 0.062 and 0.063 read back to
/// 16, and the tie goes away from zero, as `.N` rounds.
#[test]
fn a_tie_at_three_decimals_goes_away_from_zero() {
    assert_eq!(fixed_shortest(16), "0.063");
    assert_eq!(fixed_shortest(-16), "-0.063");
}

/// The number of decimals `shown` has.
fn decimals(shown: &str) -> u32 {
    shown.split_once('.').map_or(0, |(_, f)| f.len() as u32)
}

/// The nearest decimal of `d` places to raw `m` (a magnitude), in units of
/// 10^-d, ties away from zero: f64 holds m · 10^d / 256 exactly for d ≤ 3,
/// and `round` rounds half away from zero.
fn nearest(m: i64, d: u32) -> i64 {
    (m as f64 * 10f64.powi(d as i32) / 256.0).round() as i64
}

/// Every `fx` value reads back from what it shows (the literal reader,
/// 04 ▸ 6: nearest 1/256, ties away from zero), and no decimal of fewer
/// places reads back to it.
#[test]
fn every_fx_value_round_trips_through_its_shortest_decimal() {
    for raw in Scalar::Fx.lo()..=Scalar::Fx.hi() {
        let shown = fixed_shortest(raw);
        let back = fixed_literal(&shown, Scalar::Fx).unwrap_or_else(|e| panic!("{shown}: {e:?}"));
        assert_eq!(back.raw, raw, "{raw} shows {shown}");
        assert!(!shown.ends_with('0') || !shown.contains('.'), "{shown}");
        assert!(!shown.ends_with('.'), "{shown}");
        let d = decimals(&shown);
        assert!(d <= 3, "{shown}");
        let m = raw.abs();
        for fewer in 0..d {
            let q = nearest(m, fewer);
            let read = (q as f64 * 256.0 / 10f64.powi(fewer as i32)).round() as i64;
            assert_ne!(read, m, "{raw} shows {shown}, but {fewer} places read back");
        }
    }
}

/// `px` has the same eight fraction bits, so its decimals are `fx`'s with
/// a wider whole part: every fraction under whole parts at both ends and
/// around zero.
#[test]
fn px_values_round_trip_through_their_shortest_decimal() {
    for whole in [-32768i64, -32767, -129, -1, 0, 1, 128, 32766, 32767] {
        for frac in 0..256 {
            let raw = whole * 256 + frac;
            let shown = fixed_shortest(raw);
            let back = fixed_literal(&shown, Scalar::Px).unwrap();
            assert_eq!(back.raw, raw, "{raw} shows {shown}");
            assert!(decimals(&shown) <= 3, "{shown}");
        }
    }
}

#[test]
fn n_places_round_half_away_from_zero_with_a_carry() {
    for (raw, places, shown) in [
        (511, 2, "2.00"),
        (511, 1, "2.0"),
        (511, 3, "1.996"),
        (26, 1, "0.1"),
        (26, 0, "0"),
        (128, 0, "1"),
        (-128, 0, "-1"),
        (16, 3, "0.063"),
        (16, 2, "0.06"),
        (384, 2, "1.50"),
        (1, 8, "0.00390625"),
        (-1, 2, "0.00"),
        (-1, 3, "-0.004"),
        (0, 2, "0.00"),
        (Scalar::Fx.lo(), 1, "-128.0"),
        (Scalar::Fx.hi(), 0, "128"),
        (Scalar::Px.lo(), 2, "-32768.00"),
    ] {
        assert_eq!(fixed_places(raw, places), shown, "raw {raw} .{places}");
    }
}

/// Past eight places every digit of a fixed-point value is 0 (256 divides
/// 10^8), so the format stops at eight.
#[test]
fn eight_places_are_exact() {
    assert_eq!(MAX_DECIMALS, 8);
    for raw in Scalar::Fx.lo()..=Scalar::Fx.hi() {
        let shown = fixed_places(raw, MAX_DECIMALS);
        let back = fixed_literal(&shown, Scalar::Fx).unwrap();
        assert!(back.exact, "{shown}");
        assert_eq!(back.raw, raw, "{shown}");
    }
}

/// Every `fx` value at every place count against f64, which holds
/// m · 10^n / 256 exactly for n ≤ 8 and rounds half away from zero.
#[test]
fn every_fx_value_at_every_place_count_is_its_nearest() {
    for raw in Scalar::Fx.lo()..=Scalar::Fx.hi() {
        for places in 0..=MAX_DECIMALS {
            let q = (raw.abs() as f64 * 10f64.powi(places as i32) / 256.0).round() as i64;
            let digits = format!("{q:0>width$}", width = places as usize + 1);
            let (whole, frac) = digits.split_at(digits.len() - places as usize);
            let mut want = if places == 0 {
                whole.to_owned()
            } else {
                format!("{whole}.{frac}")
            };
            if raw < 0 && q != 0 {
                want.insert(0, '-');
            }
            assert_eq!(fixed_places(raw, places), want, "raw {raw} .{places}");
        }
    }
}
