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
