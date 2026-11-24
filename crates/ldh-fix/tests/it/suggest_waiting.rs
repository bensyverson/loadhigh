//! The suggestions of the diagnostics audit ▸ Part 1 §1, Waiting, effects
//! and callables: each is left by plain `ldh fix`, applied by `--all`, and
//! the game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn a_loop_without_a_wait_takes_a_yield_as_its_last_statement() {
    let src = "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1\n  }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1\n    yield\n  }\n}\n"
    );
}

#[test]
fn a_one_line_loop_takes_its_yield_after_a_semicolon() {
    let src = "var n: u8 = 0\nscene Main {\n  loop { n += 1 }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop { n += 1; yield }\n}\n"
    );
}

#[test]
fn an_empty_while_takes_a_yield() {
    let src = "var n: u8 = 0\nscene Main {\n  while n < 3 { }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  while n < 3 { yield }\n}\n"
    );
}

#[test]
fn a_loop_whose_continue_skips_the_wait_takes_no_yield() {
    // A yield at the end would not reach the path that continues.
    let src = "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1\n    if n > 2 { continue }\n    wait 1\n  }\n}\n";
    assert_eq!(suggestions_of(Code::LoopWithoutWait, src), 0);
}

#[test]
fn a_break_ending_a_match_arm_is_deleted() {
    let src = "enum Mood { idle, walk }\nvar n: u8 = 0\nproc p(m: Mood) {\n  match m {\n    .idle => { n = 1; break }\n    .walk => {\n      n = 2\n      break\n    }\n  }\n}\nscene Main { p(.idle) }\n";
    assert_eq!(
        suggested(Code::BreakOutsideLoop, src),
        "enum Mood { idle, walk }\nvar n: u8 = 0\nproc p(m: Mood) {\n  match m {\n    .idle => { n = 1 }\n    .walk => {\n      n = 2\n    }\n  }\n}\nscene Main { p(.idle) }\n"
    );
}

#[test]
fn a_break_elsewhere_takes_no_edit() {
    let src = "var n: u8 = 0\nproc p() {\n  if n > 1 { break }\n  n = 2\n}\nscene Main { p() }\n";
    assert_eq!(suggestions_of(Code::BreakOutsideLoop, src), 0);
}

#[test]
fn a_continue_ending_a_match_arm_takes_no_edit() {
    let src = "enum Mood { idle, walk }\nvar n: u8 = 0\nproc p(m: Mood) {\n  match m {\n    .idle => { continue }\n    .walk => { n = 2 }\n  }\n}\nscene Main { p(.idle) }\n";
    assert_eq!(suggestions_of(Code::BreakOutsideLoop, src), 0);
}

fn town(set: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\nactor Walker 8x8 {{\n  loop {{\n    pos.x += 1\n    wait 1\n  }}\n}}\nactor OldMan 8x8 {{\n  loop {{\n    pos.y += 1\n    wait 90\n  }}\n}}\npool walkers: Walker[2]\ntask shop() {{\n  suspend {set} {{\n    wait 60\n  }}\n}}\nscene S {{\n  spawn OldMan()\n  spawn Walker() in walkers\n  await shop()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    )
}

#[test]
fn a_kind_a_suspend_leaves_out_is_added_to_its_set() {
    assert_eq!(
        suggested(Code::WaitInLoopNoGuard, &town("walkers")),
        town("walkers, OldMan")
    );
}
