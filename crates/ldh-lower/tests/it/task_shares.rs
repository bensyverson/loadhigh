//! Leaf Ns9g9S, task sharing (project/2026-11-22-task-sharing.md): a
//! (task, awaiting trail) pair whose copies repeat past `share_ops` is
//! lowered once on that trail, with one frame and one set of race
//! records, and every `await` of it there jumps in; the rest stay copied
//! in at each `await`. These read the LIR; ldh-oracle's task_shares.rs
//! runs the same shapes against the interpreter.

use std::path::PathBuf;

use ldh_ir::lir;
use ldh_lower::{HostArt, Options};

fn lowered(name: &str, text: &str, share_ops: usize) -> lir::Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    ldh_lower::lower_with_options(&checked, &HostArt::default(), &Options { share_ops })
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The task frames of the task `name`, by symbol.
fn frames(p: &lir::Program, name: &str) -> usize {
    let suffix = format!("_{name}");
    p.memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wTask") && s.name.ends_with(&suffix))
        .count()
}

/// The `race` branch trails of the scene `scene`.
fn branches(p: &lir::Program, scene: &str) -> usize {
    let s = p
        .scenes
        .iter()
        .find(|s| s.name == scene)
        .expect("the scene");
    s.trails
        .iter()
        .filter(|t| t.trigger == lir::Trigger::Branch)
        .count()
}

const THREE: &str = r"game Three { target: dmg, edition: 1 }
var a: u8 = 0
task hold(by: u8) {
  race { wait 3 } with { wait 5 }
  a += by
}
scene S {
  await hold(1)
  await hold(2)
  await hold(3)
  loop { yield }
}
start S
";

#[test]
fn a_task_awaited_three_times_on_one_trail_is_one_body_when_shared() {
    let p = lowered("three", THREE, 0);
    assert_eq!(
        frames(&p, "hold"),
        1,
        "one frame for the trail's three awaits"
    );
    assert_eq!(
        branches(&p, "S"),
        1,
        "one record for the shared body's race"
    );
}

#[test]
fn below_the_threshold_each_await_keeps_its_copy() {
    let p = lowered("three", THREE, ldh_lower::SHARE_OPS);
    assert_eq!(frames(&p, "hold"), 3);
    assert_eq!(branches(&p, "S"), 3);
}

/// A program no pair of which crosses lowers exactly as with sharing off.
#[test]
fn a_program_with_no_crossing_pair_lowers_as_with_sharing_off() {
    for text in [THREE, NESTED, HANDLERS] {
        let on = lowered("same", text, ldh_lower::SHARE_OPS);
        let off = lowered("same", text, usize::MAX);
        assert_eq!(format!("{on:?}"), format!("{off:?}"));
    }
}

const NESTED: &str = r"game Nested { target: dmg, edition: 1 }
var a: u8 = 0
task inner(by: u8) {
  race { wait 2 } with { wait 4 }
  a += by
}
task outer(by: u8) {
  await inner(by)
  await inner(by + 1)
}
scene S {
  await outer(1)
  await inner(5)
  await outer(2)
  loop { yield }
}
start S
";

#[test]
fn nested_shared_tasks_each_keep_one_frame_on_the_trail() {
    let p = lowered("nested", NESTED, 0);
    assert_eq!(frames(&p, "outer"), 1);
    assert_eq!(frames(&p, "inner"), 1);
    assert_eq!(
        branches(&p, "S"),
        1,
        "inner's race once, whatever awaits it"
    );
    let copied = lowered("nested", NESTED, usize::MAX);
    assert_eq!(frames(&copied, "inner"), 5);
    assert_eq!(branches(&copied, "S"), 5);
}

const HANDLERS: &str = r"game Handlers { target: dmg, edition: 1 }
var a: u8 = 0
task bump(by: u8) {
  wait 2
  a += by
}
scene S {
  on press a { await bump(1) }
  on press b { await bump(2); await bump(3) }
  loop { yield }
}
start S
";

/// The pair is (task, trail): a handler with one site keeps its copy, the
/// one with two shares one body of its own.
#[test]
fn each_trail_is_its_own_pair() {
    let p = lowered("handlers", HANDLERS, 0);
    assert_eq!(
        frames(&p, "bump"),
        2,
        "press a's copy, press b's shared body"
    );
}

/// Each statement whose lowering depends on the races around its site
/// keeps its task copied, whatever the threshold; a sibling task without
/// one still shares.
#[test]
fn a_task_holding_a_site_dependent_statement_stays_copied() {
    let forms = [
        ("goto", "goto T"),
        ("kill", "kill w"),
        ("emit", "emit ping"),
        ("spawn", "spawn Dot()"),
        ("suspend", "suspend others { wait 1 }"),
        ("cut", "cut { a += 1 }"),
    ];
    for (name, stmt) in forms {
        // A kill names an actor: the awaiting actor's own, passed in.
        let kill = name == "kill";
        let (param, arg) = if kill {
            (", w: Walker", ", self")
        } else {
            ("", "")
        };
        let body = format!(
            "  await odd(1{arg})\n  await odd(2{arg})\n  await plain(1)\n  await plain(2)\n  loop {{ yield }}\n"
        );
        let owner = if kill {
            format!(
                "actor Walker 8x8 {{\n{body}}}\nscene S {{\n  spawn Walker()\n  loop {{ yield }}\n}}\n"
            )
        } else {
            format!("actor Walker 8x8 {{ loop {{ yield }} }}\nscene S {{\n{body}}}\n")
        };
        let text = format!(
            "game Forms {{ target: dmg, edition: 1 }}\nvar a: u8 = 0\nevent ping\nactor Dot 8x8 {{ loop {{ yield }} }}\n\
             task odd(by: u8{param}) {{\n  if a == 99 {{ {stmt} }}\n  wait 1\n  a += by\n}}\n\
             task plain(by: u8) {{\n  wait 1\n  a += by\n}}\n\
             {owner}scene T {{ loop {{ yield }} }}\nstart S\n"
        );
        let p = lowered(name, &text, 0);
        assert_eq!(
            frames(&p, "odd"),
            2,
            "{name}: a task holding `{stmt}` keeps its copies"
        );
        assert_eq!(frames(&p, "plain"), 1, "{name}: a task without one shares");
    }
}

/// A body is lowered once, so it opts in to tearing at every site or at
/// none: sites inside and outside an `allow tear` block keep their copies.
#[test]
fn sites_inside_and_outside_allow_tear_keep_their_copies() {
    let text = r"game Tear { target: dmg, edition: 1 }
var a: u8 = 0
task bump(by: u8) {
  wait 1
  a += by
}
scene S {
  await bump(1)
  allow tear { await bump(2) }
  loop { yield }
}
start S
";
    assert_eq!(frames(&lowered("tear", text, 0), "bump"), 2);
}

/// The RPG at the default threshold: `msg`, awaited 20 times in
/// Battle.main, is shared; `hit_foe`, twice, is not.
#[test]
fn the_rpg_shares_msg_alone() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/rpg/rpg.ldh");
    let text = std::fs::read_to_string(&root).expect("the RPG");
    let p = lowered("rpg", &text, ldh_lower::SHARE_OPS);
    assert_eq!(frames(&p, "msg"), 1);
    assert_eq!(frames(&p, "hit_foe"), 2);
    assert_eq!(branches(&p, "Battle"), 1);
}
