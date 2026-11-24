//! Leaf jfh0SY: a `cut` inside an awaited task on the ROM (04 §7 ▸ `cut`;
//! 04 ▸ 4; question 519 (d)). A task's body is lowered inline in the
//! awaiting trail's script (tasks.rs), so its cut is the trail's: it
//! takes a suspend site per call site, and its body runs between ticks
//! in that script with the task's frame in place. Built through gbcli
//! and compared with the interpreter tick by tick. A cut in a `race`
//! branch, in the task or around its `await`, stays refused by name on
//! the ROM, as the interpreter stops on it.

use crate::rv114_probes::{must_agree, ticks};

/// A faded cut in a task whose body reads the task's parameter and local
/// and writes a global, the scene's `every frame` frozen around it; the
/// task awaited at two sites (a site each) and at one inside a `repeat`
/// (its site entered again).
const SCENE: &str = r#"game CutTask { target: dmg, edition: 1 }
var n: u8 = 0
var c: u8 = 0
var after: u8 = 0
var total: u16 = 0
task wipe(k: u8) {
  let m = k + 1
  wait 1
  cut fade 2 { n = m + k }
  after = n + 1
}
scene S {
  every frame { c += 1 }
  await wipe(3)
  await wipe(10)
  repeat 2 {
    await wipe(after)
    total += n as u16
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_task_agrees_with_the_interpreter() {
    must_agree("cuttask-scene", SCENE, &ticks(40));
}

/// A bare cut in a task awaited from a task: the body writes a `var`
/// local of the inner task and declares its own, and the inner task's
/// value, set in the body, reaches the outer task and the scene; a
/// `return` in another task's cut body leaves only the body.
const NESTED: &str = r#"game CutNested { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var r: u8 = 0
var after: u8 = 0
task inner(a: u8) -> u8 {
  var s: u8 = a
  cut {
    let d = a * 2
    s = d + 1
    n = s
  }
  return s
}
task outer(k: u8) -> u8 {
  wait 1
  let v = await inner(k + 1)
  return v + k
}
task early(k: u8) {
  cut {
    r = 1
    if k > 0 {
      return
    }
    r = 2
  }
  after = r + 10
}
scene S {
  got = await outer(4)
  await early(1)
  await early(0)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_nested_task_agrees_with_the_interpreter() {
    must_agree("cuttask-nested", NESTED, &ticks(20));
}

/// A `goto` in a task's cut body hands the fade-in to the new scene.
const GOTO: &str = r#"game CutGoto { target: dmg, edition: 1 }
var b: u8 = 0
var seen: u8 = 0
task leave(k: u8) {
  cut fade 2 {
    seen = k
    goto Play
  }
}
scene Title {
  wait 1
  await leave(5)
}
scene Play {
  every frame { b += 1 }
  loop { yield }
}
start Title
"#;

#[test]
fn a_goto_in_a_tasks_cut_body_agrees_with_the_interpreter() {
    must_agree("cuttask-goto", GOTO, &ticks(20));
}

/// An actor's task: the actor's script is the cutting trail, and the
/// scene's `every frame` stands still; then the same task awaited from
/// the actor's `on press` handler, whose trail cuts.
const ACTOR: &str = r#"game CutActor { target: dmg, edition: 1 }
var n: u8 = 0
var c: u8 = 0
task wipe(k: u8) {
  cut fade 2 { n = k }
}
actor A 8x8 {
  on press a {
    await wipe(n + 1)
  }
  wait 2
  await wipe(9)
  loop { yield }
}
scene S {
  spawn A
  every frame { c += 1 }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_an_actors_task_agrees_with_the_interpreter() {
    let input = r#"{"ticks": 30, "keys": [[12, ["a"]], [13, []]], "pokes": []}"#;
    must_agree("cuttask-actor", ACTOR, input);
}

/// A cut in a program that draws nothing (no text, map, sprite or
/// camera): the arming and the between-ticks path are the write queue's
/// (ldh-gb cuts.rs), and the lowering gave such a program none, so ldh-gb
/// refused it as malformed LIR ("a `cut` with no write queue"). Found
/// building this leaf, with the cut written in the trail itself.
const UNDRAWN: &str = r#"game CutUndrawn { target: dmg, edition: 1 }
var n: u8 = 0
var c: u8 = 0
actor A 8x8 {
  wait 2
  cut fade 2 { n = 9 }
  loop { yield }
}
scene S {
  spawn A
  every frame { c += 1 }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_program_that_draws_nothing_agrees_with_the_interpreter() {
    must_agree("cuttask-undrawn", UNDRAWN, &ticks(20));
}

/// What the lowering says of `source`: its refusal's text.
fn refusal(source: &str) -> String {
    let parses = vec![ldh_syntax::check("refused.ldh", source)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    match ldh_lower::lower(&checked) {
        Ok(_) => panic!("lowered"),
        Err(e) => e.to_string(),
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_race_branch_in_or_around_a_task_is_still_refused() {
    let inside = r#"game Inside { target: dmg, edition: 1 }
var n: u8 = 0
task t() {
  race {
    wait 1
    cut { n = 7 }
  } with { wait 9 }
}
scene S {
  await t()
  wait 99
}
start S
"#;
    let around = r#"game Around { target: dmg, edition: 1 }
var n: u8 = 0
task t() {
  wait 1
  cut { n = 7 }
}
scene S {
  race {
    await t()
  } with { wait 9 }
  wait 99
}
start S
"#;
    for source in [inside, around] {
        let why = refusal(source);
        assert!(why.contains("a `cut` in a `race` branch"), "{why}");
        assert!(!why.contains("task"), "{why}");
    }
}
