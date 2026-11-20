//! What code reaches through the calls it makes (ldh-lower reach.rs;
//! review rv129 F1): a kind spawned from an inlined proc, from a proc
//! inlined into another, from a task, or from a kind's own code through a
//! call, is held by every scene whose code makes that call, and what
//! hangs on those scenes (a `ram` map's reach, a layer-less text, `allow
//! tear`) follows; and a suspend site in an inlined proc has its bit.

use ldh_ir::lir::{self, Op};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
var n: u8 = 0
";

fn lowers(body: &str) -> lir::Program {
    lower_text("p", &format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{e}"))
}

fn refused(body: &str, why: &str) {
    match lower_text("p", &format!("{HEAD}{body}")) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// The scenes (walk order) holding kind `k`'s groups.
fn scenes_of(p: &lir::Program, k: usize) -> Vec<usize> {
    let mut v: Vec<usize> = p
        .groups
        .iter()
        .filter(|g| g.kind == k)
        .flat_map(|g| g.scenes.iter().copied())
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Kind `C` spawned only in scene `Away` (1), by `make`.
const ONLY_AWAY: &str = "actor C 8x8 {\n  loop {\n    n += 1\n    yield\n  }\n}\n\
     scene Level {\n  wait 3\n  goto Away\n}\n";

#[test]
fn a_kind_spawned_from_an_inlined_proc_is_held_by_the_calling_scene() {
    let p = lowers(&format!(
        "{ONLY_AWAY}proc make() {{\n  spawn C()\n}}\n\
         scene Away {{\n  make()\n  loop {{ yield }}\n}}\nstart Level\n"
    ));
    assert_eq!(scenes_of(&p, 0), vec![1]);
}

#[test]
fn a_kind_spawned_through_two_inlined_procs_is_held_by_the_calling_scene() {
    let p = lowers(&format!(
        "{ONLY_AWAY}proc make() {{\n  spawn C()\n}}\nproc outer() {{\n  make()\n}}\n\
         scene Away {{\n  outer()\n  loop {{ yield }}\n}}\nstart Level\n"
    ));
    assert_eq!(scenes_of(&p, 0), vec![1]);
}

#[test]
fn a_kind_spawned_from_an_awaited_task_is_held_by_the_awaiting_scene() {
    let p = lowers(&format!(
        "{ONLY_AWAY}task make() {{\n  wait 1\n  spawn C()\n}}\n\
         scene Away {{\n  await make()\n  loop {{ yield }}\n}}\nstart Level\n"
    ));
    assert_eq!(scenes_of(&p, 0), vec![1]);
}

/// `B`'s code calls `make`, which spawns `C`: `C` runs where `B` does.
#[test]
fn a_kind_spawned_by_another_kinds_call_is_held_where_that_kind_runs() {
    let p = lowers(
        "actor C 8x8 {\n  loop {\n    n += 1\n    yield\n  }\n}\n\
         proc make() {\n  spawn C()\n}\n\
         actor B 8x8 {\n  make()\n  loop { yield }\n}\n\
         scene Level {\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  spawn B()\n  loop { yield }\n}\nstart Level\n",
    );
    assert_eq!(scenes_of(&p, 0), vec![1]);
    assert_eq!(scenes_of(&p, 1), vec![1]);
}

/// A spawn in a proc with a parameter (question 908 (a)) is placed in its
/// caller as well, so the kind it spawns is held by the calling scene.
#[test]
fn a_kind_spawned_from_a_proc_with_a_parameter_is_held_by_the_calling_scene() {
    let p = lowers(&format!(
        "{ONLY_AWAY}proc make(k: u8) {{\n  spawn C()\n}}\n\
         scene Away {{\n  make(1)\n  loop {{ yield }}\n}}\nstart Level\n"
    ));
    assert_eq!(scenes_of(&p, 0), vec![1]);
    assert!(
        p.routines.iter().all(|r| r.name != "make"),
        "a placed proc is no routine"
    );
}

/// A kind's layer-less text, spawned in a `hud` scene directly and in one
/// without through an inlined proc: the running scene's default decides.
#[test]
fn a_kinds_text_follows_the_scenes_an_inlined_spawn_adds() {
    let p = lowers(
        "actor Sign 8x8 {\n  every frame { text \"HI\" at (1, 1) }\n}\n\
         proc make() {\n  spawn Sign()\n}\n\
         scene Level {\n  hud top 2\n  spawn Sign()\n  wait 30\n  goto Away\n}\n\
         scene Away {\n  make()\n  loop { yield }\n}\nstart Level\n",
    );
    let mut at: Vec<u16> = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Text { address, .. } => Some(*address),
            _ => None,
        })
        .collect();
    at.sort_unstable();
    assert_eq!(at, vec![0x9821, 0x9C21]);
}

/// A kind whose text opts in to tearing, spawned in an `allow tear` scene
/// and, through an inlined proc, in one without.
#[test]
fn a_kinds_allow_tear_follows_the_scenes_an_inlined_spawn_adds() {
    refused(
        "actor Sign 8x8 {\n  every frame { text \"HI\" at (1, 1) }\n}\n\
         proc make() {\n  spawn Sign()\n}\n\
         scene Level allow tear {\n  spawn Sign()\n  wait 30\n  goto Away\n}\n\
         scene Away {\n  make()\n  loop { yield }\n}\nstart Level\n",
        "scenes that differ in `allow tear`",
    );
}

/// Nine suspend sites, two of them one inlined proc's called twice: every
/// site's bit is within `wSuspend`.
#[test]
fn suspend_sites_in_an_inlined_proc_have_their_bits() {
    let direct = "  suspend others {\n    n += 1\n  }\n".repeat(7);
    let p = lowers(&format!(
        "proc hold() {{\n  suspend others {{\n    n += 2\n  }}\n}}\n\
         scene S {{\n{direct}  hold()\n  hold()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    let bytes = p.memory.symbol("wSuspend").expect("wSuspend").bytes;
    let top = p.suspend_sites.iter().map(|s| s.bit).max().expect("sites");
    assert_eq!(p.suspend_sites.len(), 9);
    assert!(
        u16::from(top) < bytes * 8,
        "bit {top} past wSuspend's {bytes} byte(s)"
    );
}

/// An `emit` in a handler's loop whose body passes a `wait until` runs
/// both in the entry and past that test's at-once run, which no block
/// stores `wEmitPos` for: refused, whether the `wait until` is the loop's
/// own or an awaited task's.
#[test]
fn an_emit_looping_past_a_tasks_wait_until_is_refused_as_the_direct_one_is() {
    let task = "task hold() {\n  wait until n > 3\n}\n";
    for wait in ["wait until n > 3", "await hold()"] {
        refused(
            &format!(
                "event go\nevent bump\n{task}\
                 scene S {{\n  on go {{\n    loop {{\n      emit bump\n      {wait}\n    }}\n  }}\n  \
                 on bump {{ n += 1 }}\n  emit go\n  loop {{ yield }}\n}}\nstart S\n"
            ),
            "an `emit` that can run both in an entry and after a `wait until`",
        );
    }
}

/// A diamond `depth` deep of `fn`s (each calling the next twice) and one
/// of K1 routines (procs with a parameter, likewise), both called from
/// the scene and from a kind: lowered once each, so reach.rs must enter
/// each body once, not once per one of the 2^depth paths to it.
fn diamond(depth: usize) -> String {
    let mut s = String::from(HEAD);
    for i in 0..depth {
        let (f, p) = if i + 1 < depth {
            (
                format!("return f{0}(x) +% f{0}(x)", i + 1),
                format!("  p{0}(x)\n  p{0}(x)\n", i + 1),
            )
        } else {
            ("return x".to_owned(), "  n +%= x\n".to_owned())
        };
        s.push_str(&format!(
            "fn f{i}(x: u8) -> u8 {{ {f} }}\nproc p{i}(x: u8) {{\n{p}}}\n"
        ));
    }
    s.push_str(
        "actor K 8x8 {\n  loop {\n    n = f0(1)\n    p0(1)\n    yield\n  }\n}\n\
         scene S {\n  spawn K()\n  loop {\n    n = f0(2)\n    p0(2)\n    yield\n  }\n}\nstart S\n",
    );
    s
}

#[test]
fn a_twenty_deep_diamond_of_calls_lowers() {
    let p = lower_text("p", &diamond(20)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.routines.len(), 40);
}

/// The best of three lowerings of an already checked program.
fn best_lowering(text: &str) -> std::time::Duration {
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the diamond does not check");
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            ldh_lower::lower(&checked).expect("the diamond lowers");
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: linearity"]
fn prerelease_timing_a_diamond_of_calls_lowers_in_linear_time() {
    let a = best_lowering(&diamond(10)).max(std::time::Duration::from_millis(2));
    let b = best_lowering(&diamond(20));
    eprintln!("depth 10 {a:?}, depth 20 {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
