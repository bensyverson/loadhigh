//! Rulings ▸ Fifty-first round 12 to 16 and the optional-chaining design
//! (project/2026-11-11-optional-chaining-design.md ▸ P2, P6, P8, P11): a
//! chain `a?.b` evaluates to `none` when a link is absent and to the plain
//! value otherwise, later links and indexes evaluated only when every link
//! before them is there; `a ?? d` evaluates `d` only when `a` is none; and
//! `==` on optionals is true for two nones (leaf 8vsKcW).

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

/// `ks[0]` is spawned, `ks[1]` never is: a pool subscript is `K?` (03 ▸
/// Optional references), so `ks[1]?.…` is the empty chain. `r` is a
/// reference to an actor killed before the reads, which reads as none.
const HEAD: &str = "game T { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  xs: u8[2] = [4, 5]
  next: K? = none
  loop { yield }
}
pool ks: K[2]
var x: u8 = 0
var y: u8 = 0
var b: bool = false
var c: bool = false
var z: u8 = 0
var r: K? = none
";

/// The record after `body` runs in tick 2, with `ks[0]` live then (a
/// member spawned in a tick is not live until the next) and `r`'s actor
/// killed in tick 1.
fn after(body: &str) -> Result<TraceRecord, RunError> {
    let files = parse_clean("t.ldh", &program(body));
    run(&files, &input(3, &[])).map(|r| r.last().cloned().expect("a record"))
}

fn program(body: &str) -> String {
    format!(
        "{HEAD}scene S {{\n  spawn K in ks\n  r = spawn K in ks\n  yield\n  if let q = r {{\n    kill q\n  }}\n  yield\n  {body}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[track_caller]
fn vars(body: &str, names: &[&str]) -> Vec<i64> {
    let rec = after(body).unwrap_or_else(|e| panic!("{body}\n{e:?}"));
    names.iter().map(|n| rec.vars[*n]).collect()
}

#[test]
fn a_chain_reads_the_field_when_present_and_the_default_when_not() {
    assert_eq!(
        vars("x = ks[0]?.hp ?? 9\n  y = ks[1]?.hp ?? 9", &["x", "y"]),
        [3, 9]
    );
}

#[test]
fn a_chain_through_a_value_reads_its_member() {
    let body =
        "ks[0]?.hp = 6\n  b = ks[0]?.pos.y == 0\n  c = ks[1]?.pos.y == 0\n  x = ks[0]?.xs[1] ?? 0";
    assert_eq!(vars(body, &["b", "c", "x"]), [1, 0, 5]);
}

#[test]
fn a_reference_to_a_killed_actor_reads_as_none() {
    assert_eq!(vars("x = r?.hp ?? 8", &["x"]), [8]);
}

#[test]
fn a_chain_of_two_links_stops_at_the_first_absent_one() {
    let body = "x = ks[0]?.next?.hp ?? 1\n  ks[0]?.next = ks[0]\n  y = ks[0]?.next?.hp ?? 1";
    assert_eq!(vars(body, &["x", "y"]), [1, 3]);
}

/// An index after a link is evaluated only when the link is there: `z` is
/// past `xs`'s end, which is a debug check only when `ks[0]` is present.
#[test]
fn an_index_after_an_absent_link_is_not_evaluated() {
    assert_eq!(vars("z = 5\n  x = ks[1]?.xs[z] ?? 2", &["x"]), [2]);
    match after("z = 5\n  x = ks[0]?.xs[z] ?? 2") {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 5, len: 2 },
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

/// `??` evaluates its right side only when the left is none (P6): a
/// division by zero there fires only for the empty chain.
#[test]
fn a_default_is_evaluated_only_when_the_value_is_none() {
    assert_eq!(vars("x = ks[0]?.hp ?? (10 / z)", &["x"]), [3]);
    match after("x = ks[1]?.hp ?? (10 / z)") {
        Err(RunError::Debug {
            check: DebugCheck::DivisionByZero,
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_default_of_a_reference_takes_the_fallback_reference() {
    let body = "x = (ks[1] ?? ks[0])?.hp ?? 0\n  y = (r ?? ks[0])?.hp ?? 0";
    assert_eq!(vars(body, &["x", "y"]), [3, 3]);
}

#[test]
fn defaults_chain_right_to_left() {
    let body = "x = ks[1]?.hp ?? r?.hp ?? ks[0]?.hp ?? 7";
    assert_eq!(vars(body, &["x"]), [3]);
}

/// `==` on optionals: present and equal, and two nones equal (P8).
#[test]
fn an_optional_equals_a_value_only_when_present_and_equal() {
    let body = "b = ks[0]?.hp == 3\n  c = ks[1]?.hp == 3";
    assert_eq!(vars(body, &["b", "c"]), [1, 0]);
    let body = "b = ks[0]?.hp != 3\n  c = ks[1]?.hp != 3";
    assert_eq!(vars(body, &["b", "c"]), [0, 1]);
}

#[test]
fn two_nones_are_equal_and_none_differs_from_a_value() {
    let body = "b = ks[1]?.hp == r?.hp\n  c = ks[0]?.hp == ks[1]?.hp";
    assert_eq!(vars(body, &["b", "c"]), [1, 0]);
}

#[test]
fn a_chain_compared_with_none_tests_presence() {
    let body = "b = ks[0]?.hp == none\n  c = ks[1]?.hp == none";
    assert_eq!(vars(body, &["b", "c"]), [0, 1]);
}

#[test]
fn a_chained_vector_compares_whole() {
    let body = "ks[0]?.pos = (8, 9)\n  b = ks[0]?.pos == (8, 9)\n  c = ks[1]?.pos == (8, 9)";
    assert_eq!(vars(body, &["b", "c"]), [1, 0]);
}

#[test]
fn a_chained_alive_is_none_for_an_absent_link() {
    let body = "b = ks[0]?.alive == true\n  c = r?.alive == none";
    assert_eq!(vars(body, &["b", "c"]), [1, 1]);
}

#[test]
fn if_let_and_guard_let_unwrap_a_chain() {
    let body = "if let h = ks[0]?.hp {\n    x = h\n  }\n  if let h = ks[1]?.hp {\n    y = h\n  } else {\n    y = 4\n  }";
    assert_eq!(vars(body, &["x", "y"]), [3, 4]);
}

/// A `match` uses a chain's value up too; a `none =>` arm on an optional
/// is refused (rulings ▸ Sixty-first round 1), so the empty chain matches
/// no constant and takes the `_` arm.
#[test]
fn a_match_on_an_empty_chain_takes_its_wildcard_arm() {
    let arms = "{\n    3 => { x = 2 }\n    _ => { x = 4 }\n  }";
    assert_eq!(vars(&format!("match ks[1]?.hp {arms}"), &["x"]), [4]);
    assert_eq!(vars(&format!("match ks[0]?.hp {arms}"), &["x"]), [2]);
}
