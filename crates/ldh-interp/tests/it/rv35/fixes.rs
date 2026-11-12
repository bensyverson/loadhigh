//! Leaf `yNevpO`'s tests beside review rv35's probes: an unchecked literal
//! its place cannot hold, wrapping and saturating vectors, and negation and
//! `abs` that fit.

use ldh_interp::RunError;

use super::{Out, VARS, of, of_top, stopped};
use crate::support::{input, parse_clean, run_refused};

/// The source of a scene running `stmts` (`;;` between statements).
fn program(stmts: &str) -> String {
    format!(
        "{VARS}scene S {{\n  {}\n  loop {{ yield }}\n}}\nstart S\n",
        stmts.replace(";;", "\n  ")
    )
}

/// Handed unchecked a program the checker refuses for a literal its place
/// cannot hold (D-LITERAL-RANGE), the interpreter stops on the literal and
/// never wraps it into the place's type: `a8 += 300` ran as `a8 += 44`.
#[test]
fn an_unchecked_literal_its_place_cannot_hold_stops_and_never_wraps() {
    for stmts in [
        "a8 = 1;;a8 += 300",
        "a8 = 1;;a8 = a8 + 300",
        "a8 = 1;;a8 += -1",
        "s8 = 9;;s8 += 128",
        "a8 = 9;;a8 %= 256",
        "a8 = 1;;a8 +|= 300",
        "a8 = 1;;a8 -%= 300",
        "a16 = 9;;a16 += 70000",
        "a32 = 9;;a32 += 4294967296",
    ] {
        let files = parse_clean("t.ldh", &program(stmts));
        let out = run_refused(&files, &input(1, &[]), "D-LITERAL-RANGE");
        assert!(
            matches!(&out, Err(e) if stopped(e).contains("D-LITERAL-RANGE")),
            "{stmts}: {:?}",
            out.map(|r| r.last().map(|l| l.vars.clone()))
        );
    }
}

/// A wrapping or saturating operator on vectors follows its plain
/// operator's vector row (04 ▸ 6, Revision 88): `-%` and `+|` take two
/// vectors componentwise, saturating at the component type's bounds, and
/// `*%` a vector and a scalar in either order. The orders no row gives, a
/// scalar beside a vector under `+%` or `+|`, are refused.
#[test]
fn wrapping_and_saturating_vectors_follow_their_plain_rows() {
    for (stmts, name, want) in [
        ("vel = (1, 1);;vel = vel -% vel", "vel.x", 0),
        ("vel = (1, 1);;vel = 3 *% vel", "vel.x", 768),
        ("vel = (100, 1);;vel = vel *% 2", "vel.x", -14336),
        ("v = (32767, 1);;v = v +| v", "v.x", 8388607),
        ("v = (-32768, 1);;v = v -| (1, 0)", "v.x", -8388608),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
    for stmts in ["v = v +% 2", "v = 2 +% v", "v = v +| 2"] {
        assert_eq!(
            of(stmts, "v.x"),
            Out::Refused(vec!["D-TYPE-MISMATCH".into()]),
            "{stmts}"
        );
    }
}

/// Handed unchecked a vector under an operator with no row for it, the
/// interpreter stops typed, never panics.
#[test]
fn an_unchecked_vector_with_no_row_stops_typed() {
    for stmts in ["v = v +% 2", "v = 2 +| v"] {
        let files = parse_clean("t.ldh", &program(stmts));
        let out = run_refused(&files, &input(1, &[]), "D-TYPE-MISMATCH");
        assert!(
            matches!(&out, Err(RunError::Unsupported(u)) if u.what.contains("no row")),
            "{stmts}: {:?}",
            out.map(|_| ())
        );
    }
}

/// Unary `-` and `abs` on literal-only locals and literals that fit: the
/// local computes in its type, a literal stays exact.
#[test]
fn negation_and_abs_that_fit_run() {
    for (top, stmts, name, want) in [
        ("", "a8 = abs(-5)", "a8", 5),
        ("", "s8 = abs(-5)", "s8", 5),
        ("", "var k = -1;;s16 = abs(k) as i16", "s16", 1),
        ("", "var k = 5;;a8 = abs(k)", "a8", 5),
        ("", "var k = -127;;s8 = -k", "s8", 127),
        ("", "var k = 1.5;;f = -k", "f", -384),
        ("", "var k = 0;;a8 = ~k", "a8", 255),
        ("let N = 128", "s16 = -N", "s16", -128),
        ("", "s8 = -(128)", "s8", -128),
        ("", "p = 2.0;;p = p + -1.5", "p", 128),
    ] {
        assert_eq!(of_top(top, stmts, name), Out::Ran(want), "{stmts}");
    }
}
