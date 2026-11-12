//! The leaf's second criterion: each debug check (04 ▸ 6, 04 ▸ 4) has a
//! program that fires it and one that does not. A check fires as a typed
//! `RunError::Debug`, never a panic, at the tick its statement runs.

use ldh_interp::{DebugCheck, RunError};
use ldh_tables::{Narrowing, Scalar, Value};

use crate::support::{input, parse_clean, run};

/// Runs a program whose scene script is `script`, after `items`, for two
/// ticks: the debug check, if any, fires in tick 0.
fn outcome(items: &str, script: &str) -> Result<(), RunError> {
    let source = format!(
        "game T {{ target: dmg, edition: 1 }}\n{items}\nscene S {{\n{script}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &source);
    run(&files, &input(2, &[])).map(|_| ())
}

fn fired(items: &str, script: &str) -> DebugCheck {
    match outcome(items, script) {
        Err(RunError::Debug { tick: 0, check }) => check,
        other => panic!("expected a debug check in tick 0, got {other:?}"),
    }
}

fn clean(items: &str, script: &str) {
    if let Err(e) = outcome(items, script) {
        panic!("expected no debug check, got {e:?}");
    }
}

#[test]
fn a_checked_as_that_narrows_fires() {
    let got = fired("var big: u16 = 300\nvar small: u8 = 0", "small = big as u8");
    let want = Narrowing {
        from: Value::new(300, Scalar::U16),
        to: Scalar::U8,
    };
    assert_eq!(got, DebugCheck::Narrowing(want));
}

#[test]
fn a_checked_as_that_fits_does_not_fire() {
    clean("var big: u16 = 200\nvar small: u8 = 0", "small = big as u8");
}

#[test]
fn a_wrapping_as_never_fires() {
    clean(
        "var big: u16 = 300\nvar small: u8 = 0",
        "small = big as! u8",
    );
}

#[test]
fn a_compound_assignment_whose_operand_narrows_fires() {
    // `small += big` mixes types under the hard line (rulings ▸ Fifty-second
    // round 4 (7)); the remedy writes the checked conversion out.
    let got = fired(
        "var big: u16 = 300\nvar small: u8 = 0",
        "small += big as u8",
    );
    assert!(matches!(got, DebugCheck::Narrowing(_)), "{got:?}");
}

#[test]
fn a_compound_assignment_whose_operand_fits_does_not_fire() {
    clean(
        "var big: u16 = 250\nvar small: u8 = 0",
        "small += big as u8",
    );
}

#[test]
fn division_by_zero_fires() {
    let got = fired("var d: u8 = 0\nvar q: u8 = 10", "q = q / d");
    assert_eq!(got, DebugCheck::DivisionByZero);
}

#[test]
fn division_by_a_nonzero_value_does_not_fire() {
    clean("var d: u8 = 2\nvar q: u8 = 10", "q = q / d");
}

#[test]
fn abs_of_the_signed_minimum_overflows() {
    let got = fired("var n: i8 = -128\nvar m: i8 = 0", "m = abs(n)");
    assert_eq!(got, DebugCheck::AbsOverflow(Value::new(-128, Scalar::I8)));
}

#[test]
fn abs_of_another_value_does_not_fire() {
    clean("var n: i8 = -127\nvar m: i8 = 0", "m = abs(n)");
}

#[test]
fn an_index_past_the_end_fires() {
    let got = fired("var a: u8[4]\nvar i: u8 = 4\nvar x: u8 = 0", "x = a[i]");
    assert_eq!(got, DebugCheck::Bounds { index: 4, len: 4 });
}

#[test]
fn an_index_inside_the_array_does_not_fire() {
    clean("var a: u8[4]\nvar i: u8 = 3\nvar x: u8 = 0", "x = a[i]");
}

#[test]
fn a_write_past_the_end_fires() {
    let got = fired("var a: u8[4]\nvar i: u8 = 9", "a[i] = 1");
    assert_eq!(got, DebugCheck::Bounds { index: 9, len: 4 });
}

#[test]
fn a_loop_past_its_bound_in_a_proc_fires() {
    let items = "var n: u8 = 0\nproc spin() {\n  while n < 10 max 3 { n += 1 }\n}";
    let got = fired(items, "spin()");
    assert_eq!(got, DebugCheck::LoopBound { max: 3 });
}

#[test]
fn a_loop_inside_its_bound_in_a_proc_does_not_fire() {
    let items = "var n: u8 = 0\nproc spin() {\n  while n < 10 max 10 { n += 1 }\n}";
    clean(items, "spin()");
}

/// In a script the count is of iterations since the last wait (04 ▸ 4),
/// so a loop that waits every iteration never exhausts `max 2`.
#[test]
fn a_script_loop_that_waits_resets_its_count() {
    clean("var n: u8 = 0", "while n < 5 max 2 {\n  n += 1\n  yield\n}");
}

#[test]
fn a_script_loop_past_its_bound_without_waiting_fires() {
    let got = fired("var n: u8 = 0", "while n < 5 max 2 { n += 1 }");
    assert_eq!(got, DebugCheck::LoopBound { max: 2 });
}

#[test]
fn as_to_an_enum_past_its_members_fires() {
    let items = "enum Mode { calm, cross }\nvar k: u8 = 2\nvar m: Mode = Mode.calm";
    let got = fired(items, "m = k as Mode");
    assert_eq!(
        got,
        DebugCheck::EnumRange {
            value: 2,
            members: 2
        }
    );
}

#[test]
fn as_to_an_enum_inside_its_members_does_not_fire() {
    let items = "enum Mode { calm, cross }\nvar k: u8 = 1\nvar m: Mode = Mode.calm";
    clean(items, "m = k as Mode");
}
