//! `ring<T, N>` storage and its five methods (03 ▸ Types, Revisions 95
//! and 131): a fixed-capacity stack, `pop` and `top` giving `T?`, a ring
//! place in a scene, an actor, a top-level `var` and a local, read through
//! a parameter and called through a chain. A push on a full ring stops the
//! run until S4's G22 is ruled (question 600).

use ldh_interp::{Control, RunError, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

const GAME: &str = "\
game Rings { target: dmg, edition: 1 }

record Move { x: u8, flag: bool }

var popped: u8 = 0
var second: u8 = 0
var topped: u8 = 0
var count: u8 = 0
var after: u8 = 0
var empty_pop: u8 = 0
var empty_top: u8 = 0
var mx: u8 = 0
var mflag: bool = false
var g: ring<u8, 3>
var seen: u8 = 0
var hit: bool = false
var chained: u8 = 0
var left: u8 = 0

actor Ball 8x8 {
  trail: ring<u8, 4>
}

fn depth(r: ring<u8, 3>) -> u8 { return r.size() }

scene Lifo {
  h: ring<u8, 4>
  moves: ring<Move, 2>
  Lifo.h.push(1)
  Lifo.h.push(2)
  Lifo.h.push(3)
  let a = Lifo.h.pop() else { return }
  popped = a
  let b = Lifo.h.pop() else { return }
  second = b
  topped = Lifo.h.top() ?? 0
  count = Lifo.h.size()
  Lifo.h.clear()
  after = Lifo.h.size()
  empty_pop = Lifo.h.pop() ?? 99
  empty_top = Lifo.h.top() ?? 77
  Lifo.moves.push(Move(x: 5, flag: true))
  let m = Lifo.moves.pop() else { return }
  mx = m.x
  mflag = m.flag
  wait 1
}

scene Empty {
  h: ring<u8, 2>
  let a = Empty.h.pop() else {
    hit = true
    return
  }
  popped = a
}

scene Global {
  g.push(4)
  g.push(5)
  seen = depth(g)
  if let t = g.top() { topped = t }
}

scene Again {
  h: ring<u8, 2>
  Again.h.push(9)
  count = Again.h.size()
  wait press select
  goto Again
}

scene Full {
  h: ring<u8, 2>
  Full.h.push(1)
  Full.h.push(2)
  Full.h.push(3)
}

scene Chain {
  spawn Ball()
  let b: Ball? = Ball
  Ball.trail.push(6)
  chained = b?.trail.pop() ?? 0
  left = Ball.trail.size()
}

var e: ring<u8, 3> = []
var copied: u8 = 0

scene Literal {
  var mine: ring<u8, 2> = []
  mine.push(8)
  e.push(1)
  e.push(2)
  g = e
  e.clear()
  copied = g.size() * 10 + e.size()
  local_top = mine.top() ?? 0
}

var local_top: u8 = 0
var live_ref: bool = false
var dead_none: bool = false

scene Refs {
  rs: ring<Ball, 2>
  spawn Ball()
  wait 1
  if Ball.alive {
    Refs.rs.push(Ball)
    Refs.rs.push(Ball)
  }
  let x = Refs.rs.pop() else { return }
  live_ref = x.alive
  kill x
  wait 1
  if let y = Refs.rs.top() { dead_none = false } else { dead_none = true }
}

scene Indexed {
  e.push(1)
  copied = e[0]
}

scene Walked {
  e.push(1)
  for x in e { copied = x }
}

start Lifo
";

fn outcome(name: &str, body: &str) -> TestOutcome {
    let source = format!("{GAME}\n{body}");
    let files = parse_clean("t.ldh", &source);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let options = TestOptions {
        only: Some(name.to_owned()),
        step_budget: STEPS_PER_TICK,
    };
    let mut reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    assert_eq!(reports.len(), 1);
    reports.remove(0).outcome
}

fn passes(name: &str, body: &str) {
    let o = outcome(name, body);
    assert!(matches!(o, TestOutcome::Passed), "{o:?}");
}

#[test]
fn push_and_pop_are_last_in_first_out() {
    passes(
        "R1",
        "test R1 \"lifo\" {\n  tick 1\n  expect popped == 3 && second == 2 && topped == 1 && count == 1\n}",
    );
}

#[test]
fn clear_empties_and_an_empty_ring_gives_none() {
    passes(
        "R2",
        "test R2 \"clear\" {\n  tick 1\n  expect after == 0 && empty_pop == 99 && empty_top == 77\n}",
    );
}

#[test]
fn a_ring_of_records_gives_back_the_record() {
    passes(
        "R3",
        "test R3 \"records\" {\n  tick 1\n  expect mx == 5 && mflag\n}",
    );
}

#[test]
fn let_else_takes_the_else_on_an_empty_ring() {
    passes(
        "R4",
        "test R4 \"empty\" in Empty {\n  tick 1\n  expect hit && popped == 0\n}",
    );
}

#[test]
fn a_top_level_ring_reads_through_a_parameter_and_if_let() {
    passes(
        "R5",
        "test R5 \"global\" in Global {\n  tick 1\n  expect seen == 2 && topped == 5\n}",
    );
}

#[test]
fn a_scene_ring_starts_empty_at_each_scene_start() {
    passes(
        "R6",
        "test R6 \"fresh\" in Again {\n  tick 1\n  expect count == 1\n  press select\n  tick 2\n  expect count == 1\n}",
    );
}

#[test]
fn an_actor_ring_through_a_chain() {
    passes(
        "R7",
        "test R7 \"chain\" in Chain {\n  tick 1\n  expect chained == 6 && left == 0\n}",
    );
}

#[test]
fn an_empty_literal_starts_a_ring_and_assignment_copies_one() {
    passes(
        "R9",
        "test R9 \"literal\" in Literal {\n  tick 1\n  expect copied == 20 && local_top == 8\n}",
    );
}

#[test]
fn a_ring_of_references_pops_a_killed_actor_as_none() {
    passes(
        "R10",
        "test R10 \"refs\" in Refs {\n  tick 3\n  expect live_ref && dead_none\n}",
    );
}

/// The text of the unsupported stop test `name` ends in.
fn stop(name: &str, body: &str) -> String {
    let o = outcome(name, body);
    let TestOutcome::Stopped { error, .. } = o else {
        panic!("{o:?}");
    };
    match error {
        RunError::Unsupported(u) => format!("{} at {}", u.what, u.at),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_push_on_a_full_ring_stops_the_run_until_g22_is_ruled() {
    let text = stop("R8", "test R8 \"full\" in Full {\n  tick 1\n}");
    assert!(text.contains("full ring"), "{text}");
    assert!(text.contains("Full.h.push(3)"), "{text}");
}

#[test]
fn an_index_into_a_ring_and_a_for_over_one_stop_on_the_open_order() {
    let text = stop("R11", "test R11 \"index\" in Indexed {\n  tick 1\n}");
    assert!(text.contains("question 601"), "{text}");
    assert!(text.ends_with("at e[0]"), "{text}");
    let text = stop("R12", "test R12 \"walk\" in Walked {\n  tick 1\n}");
    assert!(text.contains("question 601"), "{text}");
}
