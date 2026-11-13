//! The hard line's overflow debug check (rulings ▸ Fifty-second round 1,
//! question 384; 04 §6 ▸ Rounding): an integer `+`, `-` or `*` whose exact
//! result its type does not hold stops the run, naming the operator, the
//! operands and the value the ROM keeps; unary `-` and `/` at a signed
//! minimum stop the same way (question 400), and so does fixed point's
//! `+ - * /` (question 399 (a)). `+% -% *%` and
//! their compound forms wrap, and `x op= e` is exactly `x = x op e`.

use ldh_interp::{DebugCheck, OverflowOp, RunError};
use ldh_ir::TraceRecord;
use ldh_tables::Scalar;

use crate::support::{input, parse_clean, run};

const VARS: &str = "var a: u8 = 250\nvar b: u8 = 10\nvar c: u8 = 0\nvar hp: u8 = 3\nvar d: u8 = 9\nvar n: i8 = -128\nvar m: i8 = 0\nvar one: i8 = -1\nvar w: u16 = 0";

fn outcome(script: &str) -> Result<Vec<TraceRecord>, RunError> {
    let source = format!(
        "game T {{ target: dmg, edition: 1 }}\n{VARS}\nscene S {{\n{script}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &source);
    run(&files, &input(2, &[]))
}

fn fired(script: &str) -> DebugCheck {
    match outcome(script) {
        Err(RunError::Debug { tick: 0, check }) => check,
        other => panic!("expected a debug check in tick 0, got {other:?}"),
    }
}

/// The value of `name` after a run that stops nowhere.
fn after(script: &str, name: &str) -> i64 {
    let r = outcome(script).unwrap_or_else(|e| panic!("expected no stop, got {e:?}"));
    r.last().expect("a record").vars[name]
}

/// `a op b` overflowing in `ty`, the ROM keeping `wrapped`.
fn overflow(op: OverflowOp, ty: Scalar, a: i64, b: i64, wrapped: i64) -> DebugCheck {
    DebugCheck::Overflow {
        op,
        ty,
        a,
        b,
        wrapped,
    }
}

#[test]
fn a_u8_sum_past_255_stops() {
    assert_eq!(
        fired("  c = a + b"),
        overflow(OverflowOp::Add, Scalar::U8, 250, 10, 4)
    );
}

#[test]
fn a_u8_difference_below_0_stops() {
    assert_eq!(
        fired("  hp = hp - d"),
        overflow(OverflowOp::Sub, Scalar::U8, 3, 9, 250)
    );
}

#[test]
fn a_u8_product_past_255_stops() {
    assert_eq!(
        fired("  c = b * b * b"),
        overflow(OverflowOp::Mul, Scalar::U8, 100, 10, 232)
    );
}

#[test]
fn a_literal_operand_takes_its_partners_type_and_overflows_there() {
    assert_eq!(
        fired("  c = a + 10"),
        overflow(OverflowOp::Add, Scalar::U8, 250, 10, 4)
    );
}

#[test]
fn arithmetic_that_fits_does_not_stop() {
    assert_eq!(after("  c = a + 5", "c"), 255);
    assert_eq!(after("  c = d - hp", "c"), 6);
    assert_eq!(after("  c = b * 25", "c"), 250);
}

#[test]
fn the_wrapping_operators_wrap() {
    assert_eq!(after("  c = a +% b", "c"), 4);
    assert_eq!(after("  c = hp -% d", "c"), 250);
    assert_eq!(after("  c = b *% b *% b", "c"), 232);
    // A wrap is in the operands' one type, `u8`, so it reaches a `u16`
    // place as 250, not as an `i16` -6 would.
    assert_eq!(after("  w = hp -% d", "w"), 250);
}

#[test]
fn a_compound_assignment_is_its_operator() {
    assert_eq!(
        fired("  hp -= d"),
        overflow(OverflowOp::Sub, Scalar::U8, 3, 9, 250)
    );
    assert_eq!(after("  hp -%= d", "hp"), 250);
    assert_eq!(after("  hp -|= d", "hp"), 0);
    assert_eq!(after("  a +%= b", "a"), 4);
    assert_eq!(after("  b *%= 30", "b"), 44);
}

/// Question 400, provisional: checked as `+ - *` are.
#[test]
fn negation_and_division_at_a_signed_minimum_stop() {
    assert_eq!(
        fired("  m = -n"),
        overflow(OverflowOp::Neg, Scalar::I8, -128, 0, -128)
    );
    assert_eq!(
        fired("  m = n / one"),
        overflow(OverflowOp::Div, Scalar::I8, -128, -1, -128)
    );
}

/// A widening written out computes in the wider type: the remedy D-MIXED-TYPES
/// and an overflow both point at.
#[test]
fn a_sum_cast_wide_first_does_not_stop() {
    assert_eq!(after("  w = (a as u16) + (b as u16)", "w"), 260);
}

/// A literal-only local is its literals' type (03 ▸ Inference), `u8` here,
/// and a step no longer widens it (rulings ▸ Fifty-second round 1), so
/// stepping below 0 overflows, written either way.
#[test]
fn a_literal_only_local_stepping_below_0_stops() {
    let below = overflow(OverflowOp::Sub, Scalar::U8, 0, 1, 255);
    assert_eq!(fired("  var k = 0\n  k = k - 1\n  c = k"), below);
    assert_eq!(fired("  var k = 0\n  k -= 1\n  c = k"), below);
    assert_eq!(after("  var k = 0\n  k = k -% 1\n  c = k", "c"), 255);
}

/// Fixed point overflows as an integer does (question 399 (a), rulings ▸
/// Seventy-third round 11): `+`, `-`, `*`, `/` and their compound forms
/// stop, naming the raw values in 256ths; `+%` wraps on purpose.
#[test]
fn fixed_point_overflow_stops() {
    assert_eq!(
        fired("  var p: px = 32767.0\n  p = p + 1.0"),
        overflow(OverflowOp::Add, Scalar::Px, 8388352, 256, -8388608)
    );
    assert_eq!(
        fired("  var f: fx = 127.0\n  f += 1.0"),
        overflow(OverflowOp::Add, Scalar::Fx, 32512, 256, -32768)
    );
    assert_eq!(
        fired("  var f: fx = -128.0\n  f = f - 1.0"),
        overflow(OverflowOp::Sub, Scalar::Fx, -32768, 256, 32512)
    );
    assert_eq!(
        fired("  var f: fx = 64.0\n  f = f * 2.0"),
        overflow(OverflowOp::Mul, Scalar::Fx, 16384, 512, -32768)
    );
    assert_eq!(
        fired("  var f: fx = 100.0\n  f = f / 0.5"),
        overflow(OverflowOp::Div, Scalar::Fx, 25600, 128, -14336)
    );
}

/// Unary minus on fixed point is checked as its `+ - * /` are (rulings ▸
/// Seventy-eighth round 3): negating the most negative `fx` or `px` stops
/// with the same overflow, the ROM keeping the value it negated; a vector's
/// components stop as their scalars do, and every other value negates.
#[test]
fn fixed_point_negation_at_the_minimum_stops() {
    assert_eq!(
        fired("  var f: fx = -128.0\n  f = -f"),
        overflow(OverflowOp::Neg, Scalar::Fx, -32768, 0, -32768)
    );
    assert_eq!(
        fired("  var p: px = -32768.0\n  p = -p"),
        overflow(OverflowOp::Neg, Scalar::Px, -8388608, 0, -8388608)
    );
    assert_eq!(
        fired("  var p: v2 = (0.0, -32768.0)\n  p = -p"),
        overflow(OverflowOp::Neg, Scalar::Px, -8388608, 0, -8388608)
    );
    assert_eq!(
        after(
            "  var f: fx = -127.99609375\n  f = -f\n  c = (f == 127.99609375) as u8",
            "c"
        ),
        1
    );
}

/// A vector's components overflow as scalars of their type do.
#[test]
fn a_vector_component_overflows_as_its_scalar() {
    assert_eq!(
        fired("  var p: v2 = (32767.0, 0.0)\n  p = p + (1.0, 0.0)"),
        overflow(OverflowOp::Add, Scalar::Px, 8388352, 256, -8388608)
    );
}

/// `+%` on fixed point is the wrap meant on purpose.
#[test]
fn fixed_point_wraps_with_the_wrapping_operators() {
    assert_eq!(
        after(
            "  var p: px = 32767.0\n  p = p +% 1.0\n  c = (p < 0.0) as u8",
            "c"
        ),
        1
    );
}

/// `min`, `max` and `clamp` take one type (rule 6) and never overflow.
#[test]
fn min_max_and_clamp_run_in_their_one_type() {
    assert_eq!(after("  c = max(a, b)", "c"), 250);
    assert_eq!(after("  c = clamp(a, 3, 9)", "c"), 9);
    assert_eq!(after("  m = min(n, one)", "m"), -128);
}
