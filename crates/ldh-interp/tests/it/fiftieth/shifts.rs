//! Shifts are strict (rulings ▸ Fiftieth round 9; 04 ▸ 6, Shifts): the
//! count is never masked, bits shifted out are dropped, the result keeps
//! the left operand's type, and a count at or past that type's width gives
//! 0, or all sign bits for `>>` on a negative signed value.

use super::{records, unchecked, var};

/// Runs `y = x <op> c` for `x: ty` and each count, giving `y` each time.
fn shifted(ty: &str, x: &str, op: &str, counts: &[u32]) -> Vec<i64> {
    counts
        .iter()
        .map(|c| {
            let src = format!(
                "var x: {ty} = {x}\nvar c: u8 = {c}\nvar y: {ty} = 0\nscene S {{\n  y = x {op} c\n  loop {{ yield }}\n}}\nstart S\n"
            );
            var(&records(&src, 1, &[]), "y")[0]
        })
        .collect()
}

#[test]
fn left_shifts_at_and_past_the_width_give_zero() {
    for (ty, w) in [
        ("u8", 8),
        ("i8", 8),
        ("u16", 16),
        ("i16", 16),
        ("u32", 32),
        ("i32", 32),
    ] {
        let below = w - 1;
        let top = if ty.starts_with('i') {
            -(1i64 << below)
        } else {
            1i64 << below
        };
        assert_eq!(
            shifted(ty, "1", "<<", &[below, w, w + 1, 200]),
            [top, 0, 0, 0],
            "{ty}"
        );
    }
}

#[test]
fn right_shifts_at_and_past_the_width_give_zero_or_the_sign() {
    for (ty, w, max) in [
        ("u8", 8, "255"),
        ("u16", 16, "65535"),
        ("u32", 32, "4294967295"),
    ] {
        assert_eq!(
            shifted(ty, max, ">>", &[w - 1, w, w + 1, 255]),
            [1, 0, 0, 0],
            "{ty}"
        );
    }
    for (ty, w, min) in [
        ("i8", 8, "-128"),
        ("i16", 16, "-32768"),
        ("i32", 32, "-2147483648"),
    ] {
        assert_eq!(
            shifted(ty, min, ">>", &[w - 1, w, w + 1, 255]),
            [-1, -1, -1, -1],
            "{ty}"
        );
        assert_eq!(shifted(ty, "1", ">>", &[w - 1, w, 255]), [0, 0, 0], "{ty}");
    }
}

/// Fixed point shifts its raw bits (`fx` 16, `px` 24): the trace shows the
/// raw value.
#[test]
fn fixed_point_shifts_at_and_past_the_width() {
    assert_eq!(
        shifted("fx", "1.0", "<<", &[7, 8, 16, 17]),
        [-32768, 0, 0, 0]
    );
    assert_eq!(shifted("fx", "-0.5", ">>", &[7, 16, 40]), [-1, -1, -1]);
    assert_eq!(shifted("px", "1.0", "<<", &[15, 16, 24]), [-8388608, 0, 0]);
    assert_eq!(shifted("px", "-1.0", ">>", &[8, 24, 30]), [-1, -1, -1]);
}

/// The outcome of `y = <expr>` for `y: i32`, run whether or not the checker
/// refuses it: a shift of two literals past 64 bits is to become a compile
/// error (question 343 (a), the checker's leaf), and the interpreter must
/// still give it a typed outcome.
fn literal_outcome(expr: &str) -> Result<i64, ldh_interp::RunError> {
    unchecked(&literal_src(expr), 1).map(|r| r[0].vars["y"])
}

/// The program `y = expr`, `y` an `i32`, without the test head.
fn literal_src(expr: &str) -> String {
    format!("var y: i32 = 0\nscene S {{\n  y = {expr}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// On literals alone a shift is exact (04 ▸ 6): one whose value is past
/// 64 bits stops with the literal limit, never a masked or clamped count.
#[test]
fn a_shift_of_two_literals_is_exact_or_past_64_bits() {
    assert_eq!(literal_outcome("(1 << 62) >> 40"), Ok(1 << 22));
    assert_eq!(literal_outcome("(0 << 100) + 1"), Ok(1));
    assert_eq!(literal_outcome("(-8 >> 100) + 0"), Ok(-1));
    // -1 << 63 is the 64-bit minimum, exact: the elaborator folds it, and
    // today's checker refuses it (D-LITERAL-RANGE) until the cut-over.
    if ldh_check::CORE_TYPING {
        assert_eq!(literal_outcome("(-1 << 63) >> 63"), Ok(-1));
    } else {
        let src = format!("{}{}", super::HEAD, literal_src("(-1 << 63) >> 63"));
        let files = crate::support::parse_clean("t.ldh", &src);
        crate::support::not_run(&files, "D-LITERAL-RANGE");
    }
    // Past 64 bits the checker refuses the fold (D-LITERAL-RANGE), and the
    // interpreter, which runs only the typed AST, does not run it (leaf
    // 52Pfen: these stopped with the literal limit, run unchecked).
    for e in ["(1 << 70) >> 70", "(3 << 62) >> 62", "(1 << 63) >> 63"] {
        let src = format!("{}{}", super::HEAD, literal_src(e));
        let files = crate::support::parse_clean("t.ldh", &src);
        crate::support::not_run(&files, "D-LITERAL-RANGE");
    }
}

/// The exact value of the 64-bit minimum `% -1` is 0 (question 343's note).
#[test]
fn the_64_bit_minimum_rem_minus_one_is_zero() {
    assert_eq!(literal_outcome("(-9223372036854775807 - 1) % -1"), Ok(0));
}

/// A compound shift: the same rule, and a literal count is a count, never
/// a value of the target's type (200 does not fit an `i8`, and need not).
/// Run unchecked, since a constant count at or past the width is to be a
/// compile error (question 343 (a)).
#[test]
fn compound_shifts_are_strict_and_take_any_count() {
    let src = "var a: u8 = 1
var b: i8 = -100
var d: i8 = 64
scene S {
  a <<= 8
  b >>= 200
  d <<= 200
  loop { yield }
}
start S
";
    let files = crate::support::parse_clean("t.ldh", &format!("{}{src}", super::HEAD));
    crate::support::not_run(&files, "D-LITERAL-RANGE");
}

/// A literal shifted by a variable has its type written (rulings ▸
/// Fifty-first round 7; it took its context's type, `y = 1 << c`), so
/// `(1 as u8) << c` is a `u8` shift: 0 at a count of 8 and past, never 256
/// narrowed and never a masked count.
#[test]
fn a_literal_shifted_by_a_variable_takes_its_written_width() {
    for (c, want) in [(7, 128), (8, 0), (9, 0), (70, 0)] {
        let src = format!(
            "var c: u8 = {c}\nvar y: u8 = 0\nscene S {{\n  y = (1 as u8) << c\n  loop {{ yield }}\n}}\nstart S\n"
        );
        assert_eq!(var(&records(&src, 1, &[]), "y"), [want], "count {c}");
    }
}
