//! A pool or a protocol as a set (03 ▸ Protocols 3, Revision 115):
//! `any(set, …)` and `all(set, …)` over a pool's live members or a
//! protocol's live conformers, and `for c in Protocol`, every live actor
//! of every conforming kind, kinds in declaration order, single and pooled
//! alike, slots in index order.

use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

const GAME: &str = "\
game Sets { target: dmg, edition: 1 }

protocol Tagged { tag: u8 }

actor Rock: Tagged 8x8 {
  tag: u8 = 0
}
pool rocks: Rock[3]

actor Boss: Tagged 8x8 {
  tag: u8 = 0
}

actor Plain 8x8 {
  tag: u8 = 0
}

var order: u16 = 0
var any_big: bool = false
var all_small: bool = true
var any_tagged_9: bool = false
var all_tagged_pos: bool = false
var empty_all: bool = false
var empty_any: bool = true

scene Main {
  empty_all = all(rocks, it.tag > 100)
  empty_any = any(rocks, it.tag == 0)
  spawn Boss(tag: 9)
  spawn Rock(tag: 1) in rocks
  spawn Rock(tag: 2) in rocks
  spawn Rock(tag: 3) in rocks
  spawn Plain(tag: 7)
  wait 1
  any_big = any(rocks, it.tag > 2)
  all_small = all(rocks, it.tag < 3)
  any_tagged_9 = any(Tagged, it.tag == 9)
  all_tagged_pos = all(Tagged, it.tag > 0)
  for t in Tagged {
    order = order * 10 + t.tag as u16
  }
}

start Main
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
fn any_and_all_over_an_empty_pool() {
    passes(
        "P1",
        "test P1 \"empty\" {\n  tick 1\n  expect empty_all && !empty_any\n}",
    );
}

#[test]
fn any_and_all_over_a_pool_read_its_live_members() {
    passes(
        "P2",
        "test P2 \"pool\" {\n  tick 2\n  expect any_big && !all_small\n}",
    );
}

#[test]
fn any_and_all_over_a_protocol_read_its_conformers_only() {
    passes(
        "P3",
        "test P3 \"protocol\" {\n  tick 2\n  expect any_tagged_9 && all_tagged_pos\n}",
    );
}

#[test]
fn for_over_a_protocol_walks_kinds_in_declaration_order_then_slots() {
    passes(
        "P4",
        "test P4 \"order\" {\n  tick 2\n  expect order == 1239\n}",
    );
}
