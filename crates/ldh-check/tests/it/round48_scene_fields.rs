//! Rulings ▸ Forty-eighth round 6 (question 222): a scene's field is judged
//! through callables, and a scene naming another scene's field is refused
//! outright (D-SCENE-NOT-CURRENT). A `proc`, `task` or `fn` names the
//! fields its body names, and those of the callables it calls; each caller
//! is judged at its call by the scenes it can run in. Tests stay free, since
//! a test chooses its scene.

use ldh_diag::Diagnostic;

fn diags(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn all(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

const REMEDY: &str = "move the field to a program-wide var, or read it only from Level's own code";

fn spawned(at: &str, actor: &str) -> String {
    format!(
        "{at} D-SCENE-NOT-CURRENT: {actor} can be spawned in Bonus, where Level.won does not exist | {REMEDY}"
    )
}

fn named(at: &str, scene: &str) -> String {
    format!(
        "{at} D-SCENE-NOT-CURRENT: {scene} names Level.won, which exists only while Level is current | {REMEDY}"
    )
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// Coin, which calls `win()`, spawned in Level and in Bonus (lines 1 to
/// 13); `win` is written after.
const COIN: &str = "actor Coin 8x8 {
  every frame {
    win()
  }
}
scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
}
scene Bonus {
  spawn Coin(pos: (8, 8))
}
var g: u8 = 0
";

#[test]
fn a_proc_an_actor_calls_is_judged_at_the_call() {
    let src = format!("{COIN}proc win() {{\n  Level.won = true\n}}\n");
    assert_eq!(all(&src), [spawned("3:5", "Coin")]);
    // The field's own place is labeled, in the callable that names it.
    let d = &diags(&src)[0];
    let labels: Vec<(u32, &str)> = d
        .secondary
        .iter()
        .map(|l| (l.span.line, l.message.as_str()))
        .collect();
    assert_eq!(labels, [(15, "proc win names Level.won")]);
}

#[test]
fn a_callable_names_what_its_callees_name() {
    let src = format!(
        "{COIN}proc win() {{\n  mark()\n}}\nproc mark() {{\n  if seen() {{ g = 1 }}\n}}\nfn seen() -> bool {{\n  return Level.won\n}}\n"
    );
    assert_eq!(all(&src), [spawned("3:5", "Coin")]);
}

#[test]
fn an_awaited_task_and_a_fn_in_an_expression_are_judged() {
    let src = "actor Coin 8x8 {
  every frame {
    if seen() { g = 1 }
  }
  await tick()
}
fn seen() -> bool {
  return Level.won
}
task tick() {
  Level.won = true
  wait 1
}
scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
}
scene Bonus {
  spawn Coin(pos: (8, 8))
}
var g: u8 = 0
";
    assert_eq!(
        all(src),
        [spawned("3:8", "Coin").replace(
            "does not exist |",
            "does not exist; and 1 more place in actor Coin |"
        )]
    );
}

#[test]
fn a_scene_naming_another_scenes_field_is_refused_outright() {
    let src = "scene Level {
  won: bool = false
  wait 1
}
scene Bonus {
  if Level.won { wait 1 }
  on press a { Level.won = false }
}
";
    assert_eq!(
        all(src),
        [named("6:6", "Bonus").replace(
            "is current |",
            "is current; and 1 more place in scene Bonus |"
        )]
    );
}

#[test]
fn a_scene_calling_a_callable_that_names_another_scenes_field_is_refused() {
    let src = "scene Level {
  won: bool = false
  wait 1
}
scene Bonus {
  win()
}
proc win() {
  Level.won = true
}
";
    assert_eq!(all(src), [named("6:3", "Bonus")]);
}

#[test]
fn pin_a_callable_its_own_scene_and_its_actors_call_is_clean() {
    clean(
        "actor Coin 8x8 {
  every frame {
    win()
  }
}
proc win() {
  Level.won = true
}
scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
  win()
}
scene Bonus {
  wait 1
}
",
    );
}

#[test]
fn pin_tests_and_uncalled_callables_stay_free() {
    clean(
        "proc win() {
  Level.won = true
}
scene Level {
  won: bool = false
  wait 1
}
scene Bonus {
  wait 1
}
test T1 \"bonus\" in Bonus {
  win()
  expect Level.won
}
",
    );
}
