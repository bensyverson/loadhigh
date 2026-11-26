//! Leaf VP90fG: `allow tear { }` blocks on the ROM (04 §7 ▸ A group over
//! B; question 518). A write made inside the block, in a proc it calls,
//! in a race branch or a `finally` inside it, opts its tick's group in to
//! tearing; a write made after it does not. Programs from ldh-interp's
//! allow_tear.rs, built through gbcli and compared with the interpreter,
//! `display` (the backlog and the tear count) included.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

/// Three texts of 60 glyphs: entries of 65 behind a header of 8, so two
/// drain in a tick and the third waits, which tears the group.
fn three_texts(indent: &str) -> String {
    let long = "x".repeat(60);
    (0..3)
        .map(|r| format!("{indent}text \"{long}\" at (0, {r})\n"))
        .collect()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_write_inside_the_block_tears_as_the_interpreters_does() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  allow tear {{\n{}  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("tear-inside", &src, &ticks(6));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wait_inside_the_block_keeps_its_later_ticks_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n    wait 1\n{}    wait 9\n  }}\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("tear-wait", &src, &ticks(6));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_proc_called_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}proc draw() {{\n{}}}\nscene Level {{\n  wait 1\n  allow tear {{ draw() }}\n  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    must_agree("tear-proc", &src, &ticks(6));
}

/// An inlined proc called both inside the block and outside it: each
/// copy of its body takes its own place's flag.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_inlined_proc_called_inside_and_outside_the_block_agrees() {
    let src = "game G { target: dmg, edition: 1 }\nproc draw() { text \"AB\" at (0, 0) }\nscene Level {\n  draw()\n  wait 1\n  allow tear { draw() }\n  wait 9\n}\nstart Level\n";
    must_agree("tear-mixed", src, &ticks(6));
}

/// A K1 routine (a proc with a parameter) called only inside the block,
/// through another routine: its writes are opted in.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_routine_called_only_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}proc draw(n: u8) {{\n  if n > 0 {{\n{}  }}\n}}\nproc outer(n: u8) {{ draw(n) }}\nscene Level {{\n  wait 1\n  allow tear {{ outer(1) }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("tear-routine", &src, &ticks(6));
}

/// A K1 routine called both inside the block and outside it: its writes
/// opt in at one call and not at the other, which one routine cannot
/// follow.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_routine_called_inside_and_outside_the_block_is_refused() {
    let src = "game G { target: dmg, edition: 1 }\nproc draw(n: u8) { if n > 0 { text \"AB\" at (0, 0) } }\nscene Level {\n  draw(1)\n  wait 1\n  allow tear { draw(1) }\n  wait 9\n}\nstart Level\n";
    agrees_or_is_refused(
        "tear-mixed-k1",
        src,
        &ticks(6),
        "both inside and outside an `allow tear` block",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_branch_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n    race {{\n      wait 1\n{}      wait 9\n    }} with {{ wait 20 }}\n  }}\n}}\nstart Level\n",
        three_texts("      ")
    );
    must_agree("tear-race", &src, &ticks(6));
}

/// A race inside the block whose losing branch holds a race of its own:
/// that race's `finally`, run as the branch is aborted, is opted in.
#[test]
fn a_losing_branchs_finally_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  allow tear {{\n    race {{ yield }} with {{\n      race {{ wait 99 }} with {{ wait 99 }} finally {{\n{}      }}\n    }}\n  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("        ")
    );
    must_agree("tear-final", &src, &ticks(6));
}

/// A `finally` inside the block, run as a `break` leaves its race.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_finally_inside_the_block_run_by_a_break_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  loop {{\n    allow tear {{\n      race {{\n        wait 1\n        break\n      }} with {{ wait 99 }} finally {{\n{}      }}\n    }}\n  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("        ")
    );
    must_agree("tear-break", &src, &ticks(6));
}

/// Writes after the block that fit the budget are not opted in, and agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_write_after_the_block_is_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n{}  }}\n  wait 1\n  text \"AB\" at (0, 5)\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("tear-after", &src, &ticks(6));
}

/// An `emit` inside the block opts in its handlers' writes until they
/// wait, which the handlers' shared code cannot follow.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_emit_inside_the_block_agrees_or_is_refused() {
    let src = format!(
        "{GAME}scene Level {{\n  on Draw {{\n{}  }}\n  wait 1\n  allow tear {{ emit Draw }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    agrees_or_is_refused(
        "tear-emit",
        &src,
        &ticks(6),
        "an `emit` inside an `allow tear` block",
    );
}
