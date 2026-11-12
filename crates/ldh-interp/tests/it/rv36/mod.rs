//! Review rv36's probes of commits 57e0765, 7022827 and b28bce7 (the hard
//! line's fixes for reviews rv33 and rv34, and the traced programs written
//! with `+%=`), on the interpreter's side: what a program the checker
//! accepts does when run. A probe marked `#[ignore = "rv36 F<n>"]` asserts
//! the correct behavior and fails today; ldh-check's tests/it/rv36 has the
//! checker's half of each finding.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

const VARS: &str = "game T { target: dmg, edition: 1 }\n\
var n: u8 = 0\nvar f: fx = 0.0\nvar g: fx = 0.0\nvar p: px = 0.0\n\
var pos: v2 = (0, 0)\nvar vel: vel2 = (0, 0)\nvar d: Dir = Dir.right\nvar ok: bool = false\n";

#[derive(Debug, PartialEq)]
enum Out {
    Refused(Vec<String>),
    Stopped(String),
    Ran(i64),
}

fn outcome(stmts: &str, name: &str) -> Out {
    let src = format!("{VARS}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n");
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

fn unsupported(o: &Out) -> bool {
    matches!(o, Out::Stopped(s) if s.starts_with("Unsupported"))
}

/// F1: `f + 200.0` checks clean and the run stops with Unsupported("a
/// fixed-point literal for an integer place"); a program `ldh check`
/// passes must not reach an Unsupported the checker should have refused.
#[test]
#[ignore = "rv36 F1"]
fn f1_an_accepted_fixed_point_literal_beside_fx_does_not_stop_the_run() {
    for s in [
        "  f = 1.0\n  f = f + 200.0\n",
        "  f = 1.0\n  f += 200.0\n",
        "  g = f + 128.0\n",
    ] {
        let o = outcome(s, "f");
        assert!(!unsupported(&o), "{s}: {o:?}");
    }
}

/// F2: `var k = 1.5; k += 200` checks clean and stores 201.5 wrapped to
/// -54.5 (raw -13952) with no debug check; `k *= 1000` stores 500 as -12.0.
#[test]
#[ignore = "rv36 F2"]
fn f2_a_fixed_point_local_stepped_past_fx_is_refused_not_wrapped() {
    for s in [
        "  var k = 1.5\n  k += 200\n  f = k\n",
        "  var k = 0.5\n  k *= 1000\n  f = k\n",
    ] {
        let o = outcome(s, "f");
        assert!(matches!(o, Out::Refused(_)), "{s}: {o:?}");
    }
}

/// F3: a `v2` stored into a `vel2` checks clean and keeps each component's
/// low bits: `pos.x` 200 becomes `vel.x` -56, `0.5 * 300.0` becomes -106.
#[test]
#[ignore = "rv36 F3"]
fn f3_a_v2_into_a_vel2_is_refused_not_wrapped() {
    for s in [
        "  pos = (200, 0)\n  vel = pos\n  ok = vel.x == -56.0\n",
        "  pos = (200, 0)\n  vel = vel + pos\n  ok = vel.x == -56.0\n",
        "  vel = (0.5, 0)\n  p = 300.0\n  vel = vel * p\n  ok = vel.x == -106.0\n",
    ] {
        let o = outcome(s, "ok");
        assert!(matches!(o, Out::Refused(_)), "{s}: {o:?}");
    }
}

/// F4: `pos + d` checks clean (typed nothing) and the run stops with
/// Unsupported("operands the checker should refuse").
#[test]
#[ignore = "rv36 F4"]
fn f4_an_accepted_vector_plus_dir_does_not_stop_the_run() {
    for s in ["  pos = pos + d\n", "  vel = (100, 0)\n  vel += d\n"] {
        let o = outcome(s, "n");
        assert!(!unsupported(&o), "{s}: {o:?}");
    }
}

/// F9: an `if` whose values have no one type is Unknown as an operand (03
/// ▸ Inference, Revision 84: "unchecked"), so a mixed pair or an
/// out-of-range literal through it checks clean. The run then stops with
/// Unsupported("operands the checker should refuse"), or, for
/// `n + (if c { 300 } else { 1 })` with `n` 3, stores 47 with no overflow
/// check: 300 becomes 44 in the `u8` and 3 + 44 is exact.
#[test]
#[ignore = "rv36 F9"]
fn f9_an_operand_if_with_no_one_type_neither_stops_nor_wraps_silently() {
    for s in [
        "  n = 3\n  n = n + (if n > 0 { 1000 as u16 } else { n })\n",
        "  n = 3\n  n += if n > 0 { 1 as u16 } else { n }\n",
    ] {
        let o = outcome(s, "n");
        assert!(!unsupported(&o), "{s}: {o:?}");
    }
    let s = "  n = 3\n  n = n + (if n > 0 { 300 } else { 1 })\n";
    assert_ne!(outcome(s, "n"), Out::Ran(47), "{s}");
}

/// Sound: `~` on a literal beside an `fx` is the exact integer, as 04 §6
/// says for a partner that is no integer: `f + ~1` is `f - 2`.
#[test]
fn a_complement_beside_fx_is_exact() {
    let s = "  f = 0.0\n  f = f + ~1\n  ok = f == -2.0\n";
    assert_eq!(outcome(s, "ok"), Out::Ran(1));
}

/// Sound: the `+%=` the three traced programs now use wraps a `u8` counter
/// past 255 with no debug check, and `+=` there stops.
#[test]
fn a_wrapping_compound_counter_passes_255_and_a_plain_one_stops() {
    assert_eq!(outcome("  n = 250\n  n +%= 10\n", "n"), Out::Ran(4));
    let o = outcome("  n = 250\n  n += 10\n", "n");
    assert!(
        matches!(&o, Out::Stopped(s) if s.contains("Overflow")),
        "{o:?}"
    );
}
