//! `race`, `par` and `finally` (04 ▸ 3, 04 ▸ 4).

use ldh_ir::Button::{A, B};
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

fn records(source: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    let src = format!("game T {{ target: dmg, edition: 1 }}\n{source}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks, keys)).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

fn two_branches(word: &str) -> String {
    format!(
        "var a: u8 = 0\nvar b: u8 = 0\nvar f: u8 = 0
scene S {{
  on press a {{
    {word} {{
      wait 2
      a = 1
    }} with {{
      wait 5
      b = 1
    }} finally {{
      f += 1
    }}
  }}
  loop {{ yield }}
}}
start S
"
    )
}

/// The first branch to complete ends a race; the other is abandoned, and
/// `finally` runs at the end.
#[test]
fn a_race_ends_with_its_first_branch() {
    let r = records(&two_branches("race"), 9, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "a"), [0, 0, 0, 1, 1, 1, 1, 1, 1]);
    assert_eq!(var(&r, "b"), [0; 9]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1, 1, 1, 1, 1]);
}

/// A `par` ends when its last branch does.
#[test]
fn a_par_ends_with_its_last_branch() {
    let r = records(&two_branches("par"), 9, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "a"), [0, 0, 0, 1, 1, 1, 1, 1, 1]);
    assert_eq!(var(&r, "b"), [0, 0, 0, 0, 0, 0, 1, 1, 1]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 0, 0, 0, 1, 1, 1]);
}

/// A `wait until` in a branch is tested at the trail's turn.
#[test]
fn a_branch_waits_until() {
    let src = "var go: u8 = 0\nvar won: u8 = 0
scene S {
  on press b { go = 1 }
  on press a {
    race {
      wait until go == 1
      won = 1
    } with {
      wait 50
      won = 2
    }
  }
  loop { yield }
}
start S
";
    let r = records(src, 6, &[(1, &[A]), (2, &[]), (4, &[B]), (5, &[])]);
    assert_eq!(var(&r, "won"), [0, 0, 0, 0, 1, 1]);
}

/// A `goto` in a branch stops the trail at once; the race's `finally`
/// runs at the statement (open question 242).
#[test]
fn a_goto_in_a_branch_runs_the_finally() {
    let src = "var f: u8 = 0
scene S {
  on press a {
    race {
      wait 50
    } with {
      wait press b
      goto T
    } finally {
      f += 1
    }
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    let r = records(src, 5, &[(1, &[A]), (2, &[]), (3, &[B]), (4, &[])]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1]);
    assert_eq!(r[3].scene, "T");
}

/// A `goto` aborts the old scene's live trails in phase 5, and their
/// `finally` bodies run then (04 ▸ 3 ▸ Lifecycle).
#[test]
fn a_goto_runs_the_finally_of_the_old_scenes_trails() {
    let src = "var f: u8 = 0
actor K 8x8 {
  loop {
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f += 10
    }
  }
}
scene S {
  on press a { goto T }
  spawn K
  race {
    loop { yield }
  } with {
    wait 99
  } finally {
    f += 1
  }
}
scene T {
  loop { yield }
}
start S
";
    let r = records(src, 4, &[(2, &[A]), (3, &[])]);
    assert_eq!(var(&r, "f"), [0, 0, 11, 11]);
}

/// A killed actor's trails are aborted when phase 5 frees it, and their
/// `finally` bodies run then (open question 243).
#[test]
fn a_kill_runs_the_finally_when_the_slot_is_freed() {
    let src = "var f: u8 = 0
actor K 8x8 {
  on press a { kill }
  race {
    wait 50
  } with {
    wait 60
  } finally {
    f += 1
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";
    let r = records(src, 4, &[(2, &[A]), (3, &[])]);
    assert_eq!(var(&r, "f"), [0, 0, 1, 1]);
}
