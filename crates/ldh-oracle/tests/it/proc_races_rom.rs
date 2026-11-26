//! Leaf fhzloS: a `race` or `par` in a proc or fn body on the ROM. A
//! proc cannot wait (D-PROC-WAITS), so its race's first branch runs to its
//! end in the statement's own turn and wins, a `par` runs every branch in
//! order, and the `finally` runs after (04 ▸ 4); the lowering had no trails
//! for such a race and stopped with an internal error ("a `race` with no
//! trails"). Programs after ldh-interp's rv100_probes.rs, built through
//! gbcli and compared with the interpreter.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// Three texts of 60 glyphs: entries of 65 behind a header of 8, so two
/// drain in a tick and the third waits, which tears the group.
fn three_texts(indent: &str) -> String {
    let long = "x".repeat(60);
    (0..3)
        .map(|r| format!("{indent}text \"{long}\" at (0, {r})\n"))
        .collect()
}

/// rv100_probes ▸ a_finally_in_a_proc_called_inside_the_block_is_opted_in.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_empty_race_with_a_finally_in_a_proc_called_inside_an_allow_tear_block_agrees() {
    let src = format!(
        "{GAME}proc draw() {{\n  race {{ }} with {{ }} finally {{\n{}  }}\n}}\nscene Level {{\n  wait 1\n  allow tear {{ draw() }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("prace-tear", &src, &ticks(6));
}

/// The first branch wins: the second never runs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_in_an_inlined_proc_runs_its_first_branch() {
    let src = format!(
        "{GAME}var n: u8 = 0\nproc draw() {{\n  race {{ n = 2 }} with {{ n = 3 }}\n  n += 1\n}}\nscene Level {{\n  wait 1\n  draw()\n  wait 9\n}}\nstart Level\n"
    );
    must_agree("prace-first", &src, &ticks(4));
}

/// A `par` runs every branch, in order, then its `finally`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_par_with_a_finally_in_a_routine_runs_every_branch() {
    let src = format!(
        "{GAME}var n: u8 = 0\nvar m: u8 = 0\nproc bump(k: u8) {{\n  par {{ n += k }} with {{ n = n * 2 }} finally {{ m = n }}\n}}\nscene Level {{\n  bump(3)\n  wait 1\n  bump(1)\n  wait 9\n}}\nstart Level\n"
    );
    must_agree("prace-par", &src, &ticks(4));
}

/// A `break` out of a race branch in a proc's loop runs the race's
/// `finally` on the way out.
#[test]
fn a_break_out_of_a_race_in_a_proc_runs_its_finally() {
    let src = format!(
        "{GAME}var n: u8 = 0\nvar m: u8 = 0\nproc spin(k: u8) {{\n  repeat 9 {{\n    race {{\n      n += k\n      if n > 6 {{ break }}\n    }} with {{ m = 99 }} finally {{ m += 1 }}\n  }}\n}}\nscene Level {{\n  spin(2)\n  wait 9\n}}\nstart Level\n"
    );
    must_agree("prace-break", &src, &ticks(3));
}

/// A `return` out of a race branch with a `finally`: the finally runs
/// first, or the lowering refuses it by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_out_of_a_race_with_a_finally_in_a_proc_agrees_or_is_refused() {
    let src = format!(
        "{GAME}var n: u8 = 0\nvar m: u8 = 0\nproc early(k: u8) {{\n  race {{\n    if k > 1 {{ return }}\n    n = 5\n  }} with {{ }} finally {{ m += 1 }}\n  n += 1\n}}\nscene Level {{\n  early(2)\n  early(0)\n  wait 9\n}}\nstart Level\n"
    );
    agrees_or_is_refused(
        "prace-return",
        &src,
        &ticks(3),
        "a `return` out of a `race`",
    );
}

/// A proc's race reached from an event's handler before it waits, and
/// from a `for` body: it runs in the statement's own turn either way.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_in_a_proc_called_from_a_handler_and_a_for_body_agrees() {
    let src = format!(
        "{GAME}var n: u8 = 0\nproc bump() {{\n  race {{ n += 1 }} with {{ n = 99 }} finally {{ n += 10 }}\n}}\nactor A 8x8 {{ loop {{ yield }} }}\npool az: A[3]\nscene Level {{\n  on Ping {{ bump() }}\n  spawn A in az\n  spawn A in az\n  wait 1\n  emit Ping\n  for a in az {{ bump() }}\n  wait 9\n}}\nstart Level\n"
    );
    must_agree("prace-nested", &src, &ticks(4));
}

/// A task's race is no proc's: it waits, and stays refused by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_in_a_task_is_still_refused() {
    let src = format!(
        "{GAME}var n: u8 = 0\ntask t() {{\n  race {{ wait 2 }} with {{ wait 3 }}\n}}\nscene S {{\n  await t()\n  n += 1\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agrees_or_is_refused("prace-task", &src, &ticks(6), "in a task");
}
