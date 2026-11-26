//! Leaf fhzloS: an `emit` inside an `allow tear` block on the ROM (04 §7 ▸
//! A group over B; question 518; patterns.md Errata 261). The handlers it
//! enters opt in every write they make before they wait, a nested emit's
//! handlers too, and the same handlers entered by an emit outside a block
//! do not. Programs after ldh-interp's allow_tear.rs, built through gbcli
//! and compared with the interpreter, `display` (the backlog and the tear
//! count) included.

use crate::rv114_probes::{must_agree, ticks};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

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
fn prerelease_a_scene_handler_entered_inside_the_block_tears_as_the_interpreters() {
    let src = format!(
        "{GAME}scene Level {{\n  on Draw {{\n{}  }}\n  wait 1\n  allow tear {{ emit Draw }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("etear-scene", &src, &ticks(6));
}

/// An actor's emit goes through the event's vector.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actors_emit_inside_the_block_agrees() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n  wait 1\n  allow tear {{ emit Draw }}\n  loop {{ yield }}\n}}\nscene Level {{\n  on Draw {{\n{}  }}\n  spawn A\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("etear-actor", &src, &ticks(6));
}

/// A handler that emits again: the nested handlers' writes opt in too,
/// and the outer handler's after the nested emit.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_nested_emits_handlers_are_opted_in() {
    let long = "x".repeat(60);
    let src = format!(
        "{GAME}scene Level {{\n  on Inner {{\n    text \"{long}\" at (0, 0)\n  }}\n  on Outer {{\n    text \"{long}\" at (0, 1)\n    emit Inner\n    text \"{long}\" at (0, 2)\n  }}\n  wait 1\n  allow tear {{ emit Outer }}\n  wait 9\n}}\nstart Level\n"
    );
    must_agree("etear-nested", &src, &ticks(6));
}

/// The same handler entered outside the block writes within the budget
/// and is not opted in; then inside it, it tears.
#[test]
fn a_handler_entered_both_inside_and_outside_the_block_agrees() {
    let src = "game G { target: dmg, edition: 1 }\nvar n: u8 = 0\nscene Level {\n  on Draw {\n    n += 1\n    text \"AB\" at (0, 0)\n    if n > 1 {\n      text \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" at (0, 1)\n      text \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" at (0, 2)\n      text \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" at (0, 3)\n    }\n  }\n  wait 1\n  emit Draw\n  wait 1\n  allow tear { emit Draw }\n  wait 9\n}\nstart Level\n";
    must_agree("etear-both", src, &ticks(7));
}

/// A handler that waits: its writes after the wait, in a later tick, are
/// not opted in, and fit the budget there.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_handlers_writes_after_its_wait_are_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  on Draw {{\n{}    wait 2\n    text \"AB\" at (0, 5)\n  }}\n  wait 1\n  allow tear {{ emit Draw }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    must_agree("etear-wait", &src, &ticks(7));
}
