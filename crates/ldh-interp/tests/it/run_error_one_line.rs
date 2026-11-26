//! A stopped run's message is one line (07 ▸ Verbs, `ldh: CODE: message`),
//! even when the statement it quotes is written over several (leaf
//! `m6SbBk`): it quotes the statement's first line, then `…`.

use ldh_interp::{Control, RunError, RunOptions, play};

use crate::support::{check, input, parse_clean};

/// Tick 0's loop runs past a step budget of 1,000, at an assignment
/// whose call is written over several lines.
const LONG: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u16 = 0
fn next(n: u16) -> u16 {
  return n + 1
}
scene Play {
  while true max 60000 {
    c = next(
      c
    )
  }
  loop { yield }
}
start Play
";

#[test]
fn a_budget_stop_inside_a_multi_line_statement_reads_on_one_line() {
    let files = parse_clean("l.ldh", LONG);
    let checked = check(&files);
    let options = RunOptions {
        step_budget: 1000,
        ..RunOptions::default()
    };
    let s = play(&checked, &options, &input(3, &[]), &mut |_| Control::Go).expect("began");
    let err = s.end.expect_err("the step budget stops tick 0");
    assert!(matches!(err, RunError::Limit { .. }), "{err:?}");
    let RunError::Limit { at, .. } = &err else {
        unreachable!()
    };
    let text = err.to_string();
    assert!(!text.contains('\n'), "one line: {text:?}");
    assert!(
        at.contains('\n'),
        "the quoted statement spans lines: {at:?}"
    );
    let first = at.lines().next().unwrap().trim_end();
    assert!(text.ends_with(&format!(", at `{first} …`")), "{text:?}");
}

#[test]
fn an_unsupported_stop_quotes_one_line() {
    let u = ldh_interp::Unsupported::new("this statement", "while x {\n  y\n}");
    let text = RunError::Unsupported(u).to_string();
    assert_eq!(
        text,
        "the interpreter does not run this statement yet, at `while x { …`"
    );
}

/// An outer `loop` whose `wait until` holds at once spins in one tick
/// (04 ▸ 4), with a short inner loop in every round (paint DX: the stop
/// named the inner loop's `i += 1`, whichever statement the budget's last
/// step happened to be in).
const SPIN: &str = "\
game Demo { target: dmg, edition: 1 }
var n: u8 = 0
var out: u8 = 0
scene Play {
  loop {
    wait until n == 0
    var i: u8 = 0
    while i < 5 max 5 {
      out += 1
      i += 1
    }
  }
}
start Play
";

#[test]
fn a_budget_stop_names_the_loop_that_has_not_waited_whichever_step_ends_it() {
    let files = parse_clean("l.ldh", SPIN);
    let checked = check(&files);
    for budget in 1000..1012 {
        let options = RunOptions {
            step_budget: budget,
            ..RunOptions::default()
        };
        let s = play(&checked, &options, &input(3, &[]), &mut |_| Control::Go).expect("began");
        let err = s.end.expect_err("the step budget stops tick 0");
        let text = err.to_string();
        assert!(
            text.ends_with(", at `loop { …`"),
            "budget {budget}: {text:?}"
        );
    }
}
