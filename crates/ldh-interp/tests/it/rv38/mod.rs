//! Review rv38's probes of commits e7f283d (review rv35's fixes on the hard
//! line) and bd32645 (question 366 (a): a trail stops at the end of the
//! statement during which its slot was killed). A probe marked
//! `#[ignore = "rv38 F<n>"]` asserts the behavior 04 gives and fails today;
//! the rest pin what was checked and found sound.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

mod kill;

const VARS: &str = "game T { target: dmg, edition: 1 }\n\
var a8: u8 = 0\nvar b8: u8 = 0\nvar s8: i8 = 0\nvar t8: i8 = 0\n\
var a16: u16 = 0\nvar b16: u16 = 0\nvar s16: i16 = 0\nvar t16: i16 = 0\n\
var a32: u32 = 0\nvar s32: i32 = 0\n\
var f: fx = 0.0\nvar g: fx = 0.0\nvar p: px = 0.0\nvar ok: bool = false\n\
var v: v2 = (0, 0)\nvar vel: vel2 = (0, 0)\n";

#[derive(Debug, PartialEq)]
enum Out {
    Refused(Vec<String>),
    Stopped(String),
    Ran(i64),
}

fn outcome(top: &str, stmts: &str, name: &str) -> Out {
    let body = format!("  {}", stmts.replace(";;", "\n  "));
    let src = format!("{VARS}{top}\nscene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{stmts}\n{:?}", parse.errors());
    let files = vec![parse];
    let errors: Vec<String> = ldh_check::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name().to_string())
        .collect();
    if !errors.is_empty() {
        return Out::Refused(errors);
    }
    match run(&files, &input(1, &[])) {
        Err(e) => Out::Stopped(stopped(&e)),
        Ok(r) => {
            let last: &TraceRecord = r.last().expect("a record");
            Out::Ran(last.vars[name])
        }
    }
}

fn stopped(e: &RunError) -> String {
    format!("{e:?}")
}

fn of(stmts: &str, name: &str) -> Out {
    outcome("", stmts, name)
}

fn of_top(top: &str, stmts: &str, name: &str) -> Out {
    outcome(top, stmts, name)
}

fn stopped_with(out: &Out, what: &str) -> bool {
    matches!(out, Out::Stopped(s) if s.contains(what))
}

// ---- F1: arithmetic on fixed-point literals alone is not exact -------------------

/// 04 ▸ 6, the literal row: "On literals alone an operation is exact,
/// within 64 bits". Each program checks clean and its result fits the
/// place. The interpreter computes fixed-point literals in `fx` instead:
/// forms.rs ▸ negate_fixed gives `-100.0` the type `fx` when the checker
/// gave the negation none (a literal), and arith.rs ▸ typed_pair takes two
/// fixed-point literals as `fx`. So `p = -100.0 - 100.0` stores 56.0 (raw
/// 14336) with no check, `-100.0 - 100.0 < 0.0` is false, and
/// `-(100.0 + 100.0)` is 56.0. (Pre-existing in kind: before e7f283d
/// `-100.0` was `negate(to_scalar(.., Fx))`, the same `fx`.)
#[test]
#[ignore = "rv38 F1"]
fn f1_fixed_point_literals_alone_compute_exactly_never_wrapping_in_fx() {
    for (stmts, name, want) in [
        ("p = -100.0 - 100.0", "p", -51200),
        ("p = -100.0 + -100.0", "p", -51200),
        ("p = -(100.0 + 100.0)", "p", -51200),
        ("p = -128.0 * 2.0", "p", -65536),
        ("v = (-100.0 - 100.0, 0)", "v.x", -51200),
        ("ok = -100.0 - 100.0 < 0.0", "ok", 1),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
}

/// F1's other face: where an operand is a fixed-point literal `fx` cannot
/// hold, the run stops with Unsupported("a fixed-point literal for an
/// integer place") although the program checks clean and the exact result
/// fits: `f = 128.0 - 1.0` is 127.0, `p = 0.0 - 128.0` is -128.0. The
/// `-128.0` that e7f283d fixed for unary `-` is still refused as a
/// subtraction.
#[test]
#[ignore = "rv38 F1"]
fn f1_a_fixed_point_literal_past_fx_in_literal_arithmetic_does_not_stop() {
    for (stmts, name, want) in [
        ("f = 128.0 - 1.0", "f", 32512),
        ("f = 0.0 - 128.0", "f", -32768),
        ("p = 0.0 - 128.0", "p", -32768),
        ("p = 100.0 - 200.0", "p", -25600),
        ("p = -1.0 * 200.0", "p", -51200),
        ("f = -100.0 - 100.0 + 200.0", "f", 0),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
}

// ---- F2: a tuple before a vector under a saturating operator --------------------

/// 04 ▸ 6, Revision 88: `+|` and `-|` on vectors follow `+` and `-`'s
/// vector row, where "a tuple on either side takes the other operand's
/// type" (`(4, -8) + pos`). `(2, 2) +| v` and `(2, 2) -| v` check clean,
/// and the run stops with Unsupported("a tuple the checker did not type as
/// v2 or vel2"): forms.rs ▸ tuple_expr reads the tuple's type from the
/// checker, which records none on the left of a saturating operator (it
/// does for `+`, `+%` and `-%`, and on the right of `+|`). The fix is
/// likely ldh-check's.
#[test]
#[ignore = "rv38 F2"]
fn f2_a_tuple_before_a_vector_under_a_saturating_operator_runs() {
    for (stmts, name, want) in [
        ("v = (1, 1);;v = (2, 2) +| v", "v.x", 768),
        ("v = (1, 1);;v = (2, 2) -| v", "v.x", 256),
        ("vel = (1, 1);;vel = (2, 2) +| vel", "vel.x", 768),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
}

// ---- sound: what was checked and holds -------------------------------------------

/// A literal-only local negated or `abs`ed at every signed width's minimum
/// stops, in every position (nested, parenthesized, a comparison, a
/// builtin's argument); one that fits runs; a written literal stays exact.
#[test]
fn literal_only_locals_negate_and_abs_in_their_type_at_every_width() {
    for (stmts, name, what) in [
        (
            "var k = -128;;ok = -k > 0",
            "ok",
            "Overflow { op: Neg, ty: I8",
        ),
        (
            "var k = -128;;s8 = -(k + 0)",
            "s8",
            "Overflow { op: Neg, ty: I8",
        ),
        (
            "var k = -128;;s8 = - -k",
            "s8",
            "Overflow { op: Neg, ty: I8",
        ),
        (
            "var k = -32768;;s16 = -k",
            "s16",
            "Overflow { op: Neg, ty: I16",
        ),
        (
            "var k = -2147483648;;s32 = -k",
            "s32",
            "Overflow { op: Neg, ty: I32",
        ),
        ("var k = -128;;ok = abs(k) > 0", "ok", "AbsOverflow"),
        ("var k = -32768;;s16 = abs(k)", "s16", "AbsOverflow"),
        ("var k = -2147483648;;s32 = abs(k)", "s32", "AbsOverflow"),
        (
            "var k = -128;;s16 = max(abs(k), 0) as i16",
            "s16",
            "AbsOverflow",
        ),
    ] {
        let out = of(stmts, name);
        assert!(stopped_with(&out, what), "{stmts}: {out:?}");
    }
    for (top, stmts, name, want) in [
        ("", "var k = -128;;s8 = ~k", "s8", 127),
        ("", "var k = -128;;s8 = abs(k + 1)", "s8", 127),
        ("", "var k = 300;;a16 = ~k", "a16", 65235),
        ("", "var k = -128;;s8 = k *% -1", "s8", -128),
        ("", "var k = -128;;s8 = k -| 1", "s8", -128),
        ("", "s16 = abs(-128)", "s16", 128),
        ("", "a8 = abs(-128)", "a8", 128),
        ("", "s8 = abs(-128) - 1", "s8", 127),
        ("", "s8 = abs(-128) as! i8", "s8", -128),
        ("let N = -128", "s16 = abs(N)", "s16", 128),
        ("let N = 128", "ok = s8 > -N", "ok", 1),
        ("let H = 128.0", "f = -H", "f", -32768),
        ("let H = 200.5", "p = -H", "p", -51328),
        ("", "var k = 200.5;;p = k + p", "p", 51328),
        ("", "ok = -128.0 < f", "ok", 1),
        ("", "p = max(p, -200.5)", "p", 0),
    ] {
        assert_eq!(of_top(top, stmts, name), Out::Ran(want), "{stmts}");
    }
}

/// The wrapping and saturating vector rows with a `vel2` beside a `v2`, a
/// tuple on the right, compound forms and a fixed-point scalar.
#[test]
fn wrapping_and_saturating_vectors_mixed_and_compound() {
    for (stmts, name, want) in [
        ("v = (1, 1);;vel = (1, 1);;v = vel +| v", "v.x", 512),
        ("v = (1, 1);;vel = (1, 1);;v = v +% vel", "v.x", 512),
        ("v = (1, 1);;vel = (1, 1);;v = vel -| v", "v.x", 0),
        ("v = (1, 1);;v = (2, 2) -% v", "v.x", 256),
        ("v = (1, 1);;v = v -| (2, 2)", "v.x", -256),
        ("v = (1, 1);;v +|= (2, 2)", "v.x", 768),
        ("v = (1, 1);;v -%= (2, 2)", "v.x", -256),
        ("v = (32767, 1);;v +|= v", "v.x", 8388607),
        ("vel = (1, 1);;vel *%= 2", "vel.x", 512),
        ("vel = (1, 1);;vel = 2.5 *% vel", "vel.x", 640),
        ("v = (1, 1);;f = 2.0;;v = f *% v", "v.x", 512),
        ("v = (1, 1);;v = v *% -1", "v.x", -256),
        ("v = (1, 1);;v = v +| (2.5, -128)", "v.x", 896),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
}
