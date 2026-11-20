//! Review rv29's probes of `Val::Contextual`, the interpreter's inference of
//! a shifted literal's context type, rewritten to rulings ▸ Fifty-first
//! round 7, which replaced it: a literal shifted by a count that is no
//! constant has its type written (`(1 as u16) << c`), so the shift and
//! everything after it are ordinary typed arithmetic. rv29 F2's chains stay
//! as regression tests of that arithmetic's depth and time; F3 is an
//! `emit`'s payload, stored as its binder's type. F1, F4, F5 and the
//! places Contextual typed dissolved with it (see the leaf's report).

use super::{outcome, records, var};

/// `lets` untyped locals, each the one before plus `terms` literal ones,
/// the first `(1 as u16) << c`; the last stored in a `u16`.
fn let_chain(lets: usize, terms: usize) -> String {
    let mut body = String::from("  let a0 = (1 as u16) << c\n");
    for i in 1..=lets {
        body.push_str(&format!(
            "  let a{i} = a{}{}\n",
            i - 1,
            " + 1".repeat(terms)
        ));
    }
    format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n{body}  y = a{lets}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// rv29 F2: 30 chained locals of 1,000 terms each aborted the test binary
/// with a stack overflow while the shifted literal was a Contextual tree.
/// Typed, each step is one `u16`.
#[test]
#[ignore = "pre-release: about 0.9 s alone; a depth probe; its sibling written_shifts tests stay warm"]
fn prerelease_a_chain_of_untyped_lets_on_a_shifted_value_runs() {
    let r = records(&let_chain(30, 1000), 1, &[]);
    assert_eq!(var(&r, "y"), [256 + 30_000]);
}

/// rv29 F2's time: the Contextual chain was quadratic (2.7 s in debug for
/// 6 locals of 1,000 terms). Bounded by a second here, generously.
#[test]
#[ignore = "pre-release: times a chain of lets on a shifted value"]
fn prerelease_timing_a_let_chain_on_a_shifted_literal_is_not_quadratic() {
    let start = std::time::Instant::now();
    let r = records(&let_chain(6, 1000), 1, &[]);
    assert_eq!(var(&r, "y"), [256 + 6_000]);
    let took = start.elapsed();
    assert!(took.as_secs_f64() < 1.0, "{took:?}");
}

/// rv29 F2, in one expression: a left-nested chain of 1,000 terms (the
/// checker allows 1,024) on one shifted value, which aborted the binary.
#[test]
fn the_checkers_longest_chain_on_a_shifted_value_runs() {
    let src = format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n  y = ((1 as u16) << c){}\n  loop {{ yield }}\n}}\nstart S\n",
        " + 1".repeat(1000)
    );
    let r = records(&src, 1, &[]);
    assert_eq!(var(&r, "y"), [256 + 1000]);
}

/// rv29 F2 where the stack is already deep: 63 nested `emit`s, one short
/// of the run-time bound, then a 700-term chain on a shifted value.
#[test]
fn a_700_term_chain_on_a_shifted_value_under_63_emits_runs() {
    let mut handlers = String::new();
    for i in 0..63 {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    let chain = " + 1".repeat(700);
    let src = format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  on e63 {{\n    y = ((1 as u16) << c){chain}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 2, &[(1, &[ldh_ir::Button::A])]);
    assert_eq!(var(&r, "y"), [0, 956]);
}

/// 300 terms on a `u8` shift: in `u8` throughout, 0 + 300 wraps to 44.
/// Written `+%` since the hard line, where a plain `+` past 255 is the
/// overflow debug check (rulings ▸ Fifty-second round 1, leaf `hQIjWV`).
#[test]
fn a_chain_of_300_terms_on_a_u8_shift_wraps() {
    let src = format!(
        "var c: u8 = 8\nvar y: u8 = 0\nscene S {{\n  y = ((1 as u8) << c){}\n  loop {{ yield }}\n}}\nstart S\n",
        " +% 1".repeat(300)
    );
    let r = records(&src, 1, &[]);
    assert_eq!(var(&r, "y"), [300 - 256]);
}

/// rv29 F3: the binder is a `u8` (its event declares one; until rulings ▸
/// Eighty-first round 4, the first `emit` passing one typed it), so a
/// literal payload is stored as a `u8` and `n + 251` is a `u8` sum, which
/// wraps to 0 (04 ▸ 6: a literal takes its place's type, and `+` has no
/// widening row), not the exact 256. It was passed as the literal it was
/// written (scheduler.rs ▸ event_entry). Since the hard line a plain `+`
/// past 255 is the overflow debug check, so the sum is written `+%`, which
/// still tells a `u8` (0) from the exact literal (256) (leaf `hQIjWV`).
#[test]
fn an_events_literal_payload_takes_the_binders_type() {
    let src = "var y: u8 = 0
var d: u16 = 9
scene S {
  on ping(n) {
    d = n +% 251
  }
  emit ping(y)
  emit ping(5)
  loop { yield }
}
start S
event ping(n: u8)
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "d"), [0]);
}

/// `as` is the checked cast and `as!` the wrapping one (ldh-syntax
/// ast/expr.rs ▸ CastKind; 04 ▸ 6, "checked in the interpreter unless
/// `as!`"): `((1 as u16) << c) as u8` checks 256 and stops with a
/// narrowing debug check; `as! u8` wraps it to 0.
#[test]
fn checked_and_wrapping_casts_of_a_shift() {
    let wraps = "var c: u8 = 8
var b: u8 = 9
scene S {
  b = ((1 as u16) << c) as! u8
  loop { yield }
}
start S
";
    assert_eq!(var(&records(wraps, 1, &[]), "b"), [0]);
    let checked = "var c: u8 = 8
var a: u8 = 9
scene S {
  a = ((1 as u16) << c) as u8
  loop { yield }
}
start S
";
    let out = outcome(checked, 1, &[]);
    assert!(
        matches!(out, Err(ldh_interp::RunError::Debug { .. })),
        "{out:?}"
    );
}

/// rv29 F6: where the check passes, `as` and `as!` agree, since `as!` is
/// `as` without the check (04 ▸ 6, the cast rows): 16 both ways.
#[test]
fn as_and_as_bang_agree_on_a_shift_that_passes_the_check() {
    let src = "var c: u8 = 8
var a: u8 = 9
var b: u8 = 9
scene S {
  a = (((1 as u16) << c) >> 4) as u8
  b = (((1 as u16) << c) >> 4) as! u8
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "a"), var(&r, "b")), (vec![16], vec![16]));
}
