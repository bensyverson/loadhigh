//! A reference kept past its scene's end (03 ▸ Optional references: a
//! reference is to a live actor or `none`; 04 §3 ▸ Lifecycle: every actor
//! ends with its scene). A `var` outlives the scene, so a reference it
//! holds must read `none` in the next scene, even when that scene spawns
//! an actor into the same walk group and slot, whose generation starts
//! over at the scene's start (leaf `RZBxRI`).

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn last(src: &str, ticks: u32) -> std::collections::BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(ticks, &[])).unwrap();
    rs.last().unwrap().vars.clone()
}

/// Scene T spawns a `Ball` into the group and slot the old scene's `Ball`
/// held, at generation 0 again; the `var` still holding the old one reads
/// `none` by `if let`, by `!= none` and by `==` with the new actor.
#[test]
fn a_vars_reference_reads_none_after_a_goto_into_the_same_slot() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  n: u8 = 1\n  loop {{ yield }}\n}}\n\
         var r: Ball? = none\nvar kept: bool = false\n\
         var by_let: u8 = 9\nvar by_ne: bool = true\nvar matched: bool = true\nvar n_read: u8 = 0\n\
         scene S {{\n  r = spawn Ball(n: 1)\n  wait 1\n  kept = r != none\n  goto T\n}}\n\
         scene T {{\n  let b = spawn Ball(n: 2)\n  wait 1\n  \
         if let x = r {{\n    by_let = 1\n    n_read = x.n\n  }} else {{\n    by_let = 0\n  }}\n  \
         by_ne = r != none\n  matched = r == b\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["kept"], 1, "live in its own scene");
    assert_eq!(
        v["by_let"], 0,
        "`if let` reads none (n read: {})",
        v["n_read"]
    );
    assert_eq!(v["by_ne"], 0, "`!= none` reads false");
    assert_eq!(v["matched"], 0, "not the new scene's actor");
}

/// `goto` the current scene restarts it (04 §3 ▸ Lifecycle): the actor a
/// reference named ended with the old run, and the restart's spawn into
/// the same slot is another actor.
#[test]
fn a_vars_reference_reads_none_after_the_scene_restarts() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\n\
         var r: Ball? = none\nvar runs: u8 = 0\nvar after: u8 = 9\n\
         scene S {{\n  runs = runs + 1\n  if runs == 1 {{\n    r = spawn Ball\n    wait 1\n    goto S\n  }}\n  \
         spawn Ball\n  wait 1\n  if let x = r {{ after = 1 }} else {{ after = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["runs"], 2);
    assert_eq!(v["after"], 0);
}

/// A pool's slot too: the new scene's spawn in the pool takes slot 0 at
/// generation 0, and the old reference into it reads none.
#[test]
fn a_vars_pool_reference_reads_none_after_a_goto() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\npool balls: Ball[2]\n\
         var r: Ball? = none\nvar after: u8 = 9\nvar count: u8 = 0\n\
         scene S {{\n  r = spawn Ball in balls\n  wait 1\n  goto T\n}}\n\
         scene T {{\n  spawn Ball in balls\n  wait 1\n  if let x = r {{ after = 1 }} else {{ after = 0 }}\n  \
         for b in balls {{ count = count + 1 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["count"], 1, "the new scene's spawn is live");
    assert_eq!(v["after"], 0);
}

/// A reference kept in a `var`'s array or ring reads none after the goto
/// as well: the test is at resolve, wherever the reference is stored.
#[test]
fn a_reference_in_a_vars_array_or_ring_reads_none_after_a_goto() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\n\
         var a: Ball?[1] = [none]\nvar g: ring<Ball, 2>\nvar by_array: u8 = 9\nvar by_ring: u8 = 9\n\
         scene S {{\n  let b = spawn Ball\n  a[0] = b\n  wait 1\n  if let c = a[0] {{ g.push(c) }}\n  goto T\n}}\n\
         scene T {{\n  spawn Ball\n  wait 1\n  if let x = a[0] {{ by_array = 1 }} else {{ by_array = 0 }}\n  \
         if let y = g.top() {{ by_ring = 1 }} else {{ by_ring = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["by_array"], 0);
    assert_eq!(v["by_ring"], 0);
}

/// A scene's own fields start at their defaults at every start (04 §3 ▸
/// Lifecycle), so a scene field holding a reference cannot carry one
/// across a restart.
#[test]
fn a_scene_fields_reference_starts_over_at_a_restart() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\n\
         var runs: u8 = 0\nvar after: u8 = 9\n\
         scene S {{\n  keep: Ball? = none\n  runs = runs + 1\n  if runs == 1 {{\n    S.keep = spawn Ball\n    wait 1\n    goto S\n  }}\n  \
         spawn Ball\n  wait 1\n  if let x = S.keep {{ after = 1 }} else {{ after = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["runs"], 2);
    assert_eq!(v["after"], 0);
}

const SAVING: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

/// The checker accepts a reference in a `saved` var (no rule refuses
/// one), so a `restore` in the next scene brings back a reference to an
/// actor that ended with its scene: it reads none, though the new scene
/// spawned into its slot.
#[test]
fn a_saved_reference_restored_after_a_goto_reads_none() {
    let src = format!(
        "{SAVING}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\n\
         var r: Ball? = none saved\nvar got: bool = false\nvar after: u8 = 9\n\
         scene S {{\n  r = spawn Ball\n  wait 1\n  save(0)\n  goto T\n}}\n\
         scene T {{\n  r = none\n  spawn Ball\n  wait 1\n  got = restore(0)\n  \
         if let x = r {{ after = 1 }} else {{ after = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["got"], 1);
    assert_eq!(v["after"], 0);
}

/// Across a test's `power_cycle` too: the save memory survives, the
/// actor its reference named does not, and the power-on's spawn into the
/// same slot is another actor.
#[test]
fn a_saved_reference_restored_after_a_power_cycle_reads_none() {
    let src = format!(
        "{SAVING}actor Ball 8x8 {{\n  loop {{ yield }}\n}}\n\
         var r: Ball? = none saved\nvar live: bool = false\n\
         scene S {{\n  spawn Ball\n  wait 1\n  live = Ball.alive\n  wait 100\n}}\nstart S\n\
         test T \"x\" {{\n  tick 3\n  set r = Ball\n  save(0)\n  expect r != none\n  power_cycle\n  \
         tick 3\n  expect live\n  expect restore(0)\n  expect r == none\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let options = ldh_interp::TestOptions {
        only: None,
        step_budget: ldh_interp::STEPS_PER_TICK,
    };
    let r = ldh_interp::run_tests(&checked, &options, &mut || ldh_interp::Control::Go).unwrap();
    assert_eq!(r.reports[0].outcome, ldh_interp::TestOutcome::Passed);
}

/// A stored template naming an actor's field, shown in the next scene
/// after it spawned into the same slot, stops as a stale reference does
/// (rv110 F2's rule), rather than show the new scene's actor's field.
#[test]
fn a_stored_templates_actor_hole_after_a_goto_is_a_stale_reference() {
    let mut o = crate::waits::outcomes(
        "actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
var t: text = \"\"
scene S {
  spawn Rock(id: 7)
  yield
  let r = Rock
  t = \"{r.id}\"
  goto T
}
scene T {
  spawn Rock(id: 5)
  yield
  text t at (0, 0)
  wait 100
}
start S
test X \"across\" {
  tick 6
  expect shown(\"5\")
}
",
    );
    assert_eq!(o.len(), 1, "{o:?}");
    match o.remove(0).1 {
        ldh_interp::TestOutcome::Stopped {
            error:
                ldh_interp::RunError::Debug {
                    check: ldh_interp::DebugCheck::DeadActor,
                    ..
                },
            ..
        } => {}
        other => panic!("expected DeadActor, got {other:?}"),
    }
}
