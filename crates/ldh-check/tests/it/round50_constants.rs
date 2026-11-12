//! Leaf `RZoSi3`: constants the checker can judge before run time.
//! Rulings ▸ Fiftieth round 8 and 9 (question 343): a division or a
//! remainder by a constant zero, a constant shift count at or past the
//! left operand's width, and a shift of two literals past 64 bits are
//! compile errors. And two gaps the interpreter's fixer found: a cycle of
//! top-level constants, and a literal count past `u32` in `wait` and
//! `every`.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// `body` inside `proc p(hp: u8, w: u16, s: i8, n: u8, f: fx)`; its first
/// line is 2.
fn in_proc(body: &str) -> String {
    format!("var g: u16 = 0\nproc p(hp: u8, w: u16, s: i8, n: u8, f: fx) {{\n{body}}}\n")
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

// ---- question 343: division by a constant zero ------------------------------------

#[test]
fn a_division_or_remainder_by_a_constant_zero_is_refused() {
    assert_eq!(
        report(&in_proc("  g = w / 0\n")),
        ["D-DIVIDE-BY-ZERO :3 w / 0 divides by zero | divide by a value that is never 0"]
    );
    assert_eq!(
        report(&in_proc("  g = w % (2 - 2)\n")),
        ["D-DIVIDE-BY-ZERO :3 w % (2 - 2) divides by zero | divide by a value that is never 0"]
    );
    assert_eq!(
        report(&in_proc("  g = 1 / 0\n")),
        ["D-DIVIDE-BY-ZERO :3 1 / 0 divides by zero | divide by a value that is never 0"]
    );
    assert_eq!(
        report(&in_proc("  var x = w\n  x /= 0\n  x %= 0\n  g = x\n")),
        [
            "D-DIVIDE-BY-ZERO :4 x /= 0 divides by zero | divide by a value that is never 0",
            "D-DIVIDE-BY-ZERO :5 x %= 0 divides by zero | divide by a value that is never 0"
        ]
    );
    let got = report(&in_proc("  let q: fx = f / 0.0\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-DIVIDE-BY-ZERO :3"), "{got:#?}");
}

#[test]
fn a_division_by_a_nonzero_or_unknown_value_is_clean() {
    // `%` takes one type (the hard line, rulings ▸ Fifty-second round 2),
    // so the u8 divisor is cast.
    clean(&in_proc(
        "  g = w / 2\n  g = w % (n as u16)\n  g = 0 / w\n  var x = w\n  x /= 3\n  g = x\n",
    ));
}

// ---- question 343: shift counts ----------------------------------------------------

#[test]
fn a_constant_shift_count_at_or_past_the_width_is_refused() {
    assert_eq!(
        report(&in_proc("  let a: u8 = hp << 8\n")),
        [
            "D-LITERAL-RANGE :3 8 does not fit a shift count of u8 (max 7) in hp << 8 | use a count from 0 to 7: a shift by 8 or more leaves no bits of a u8"
        ]
    );
    let got = report(&in_proc("  g = w >> 16\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-LITERAL-RANGE :3 16 does not fit a shift count of u16 (max 15)"),
        "{got:#?}"
    );
    let got = report(&in_proc("  var x = hp\n  x <<= 9\n  g = x\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-LITERAL-RANGE :4 9 does not fit a shift count of u8 (max 7)"),
        "{got:#?}"
    );
    let got = report(&in_proc("  let a: i8 = s >> 8\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-LITERAL-RANGE :3 8 does not fit"),
        "{got:#?}"
    );
}

#[test]
fn a_shift_within_the_width_or_by_a_variable_is_clean() {
    clean(&in_proc(
        "  let a: u8 = hp << 7\n  g = w >> 15\n  let b: u8 = hp << n\n  let c: u8 = hp << (n % 8)\n",
    ));
}

#[test]
fn a_shift_of_two_literals_past_64_bits_is_refused() {
    assert_eq!(
        report(&in_proc("  g = 1 << 70\n")),
        [
            "D-LITERAL-RANGE :3 1 << 70 does not fit 64 bits in literal arithmetic | use smaller values: arithmetic on literals alone is exact within 64 bits"
        ]
    );
    let got = report(&in_proc("  g = 3 << 62\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-LITERAL-RANGE :3 3 << 62"), "{got:#?}");
}

#[test]
fn a_shift_of_two_literals_within_64_bits_is_clean() {
    clean(&in_proc("  g = 1 << 15\n  g = 0 << 70\n  g = 256 >> 70\n"));
}

// ---- constant cycles ---------------------------------------------------------------

#[test]
fn a_cycle_of_top_level_constants_is_refused_once() {
    let src = "let A: u8 = B\nlet B: u8 = A\nscene Main {\n  yield\n}\n";
    assert_eq!(
        report(src),
        [
            "D-RECURSION :1 let A reads itself via B | give one of them a value that reads none of the others"
        ]
    );
}

#[test]
fn a_cycle_through_a_fn_is_refused_once() {
    let src = "let A: u8 = f()\nfn f() -> u8 {\n  return A + 1\n}\nscene Main {\n  yield\n}\n";
    assert_eq!(
        report(src),
        [
            "D-RECURSION :1 let A reads itself via f | give one of them a value that reads none of the others"
        ]
    );
}

#[test]
fn constants_that_read_each_other_without_a_cycle_are_clean() {
    clean(
        "let A: u16 = B\nlet B: u16 = C\nlet C: u16 = f(3)\nfn f(x: u16) -> u16 {\n  return x\n}\nscene Main {\n  yield\n}\n",
    );
}

// ---- counts past u32 ---------------------------------------------------------------

#[test]
fn a_wait_count_past_u32_is_refused() {
    assert_eq!(
        report("scene Main {\n  wait 4294967296\n  yield\n}\n"),
        [
            "D-LITERAL-RANGE :2 4294967296 does not fit a count of ticks (max 4294967295) in wait 4294967296 | write a count from 1 to 4294967295"
        ]
    );
    clean("scene Main {\n  wait 4294967295\n  yield\n}\n");
}

#[test]
fn an_every_count_past_u32_is_refused() {
    let got = report("scene Main {\n  every 4294967296 {\n    yield\n  }\n  yield\n}\n");
    assert_eq!(
        got,
        [
            "D-LITERAL-RANGE :2 4294967296 does not fit a count of ticks (max 4294967295) in every 4294967296 | write a count from 1 to 4294967295"
        ]
    );
    let got = report("scene Main {\n  every 99999999999999999999 { }\n  yield\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-LITERAL-RANGE :2"), "{got:#?}");
    clean("scene Main {\n  every 4294967295 { }\n  yield\n}\n");
}
