//! Leaf Ei0QfK: a field default whose code kills, spawns, emits or goes to
//! a scene, lowered to agree with the interpreter (04 ▸ 3 ▸ Spawn at the
//! statement; question 366). A default that kills its own actor ends the
//! defaults and the spawn completes; one that kills the spawner (through a
//! pool, or by an `emit` whose handler does, or by a spawn it makes) stops
//! the spawner's trail at the spawn statement. Each program is built
//! through gbcli and compared with the interpreter tick by tick
//! (crates/ldh-interp/tests/it/kill366.rs has the interpreter's side).

use crate::rv114_probes::{must_agree, ticks};

const PRESS: &str = r#"{"ticks": 5, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

/// `E`, the one actor of pool `es`, runs `BODY` when A is pressed. Spawning
/// `K` kills it through the pool in `K`'s default; spawning `L` emits
/// `boom` from its default, whose scene handler kills it; spawning `M`
/// spawns `K` from its default.
const KILLER: &str = r#"game DefaultStops { target: dmg, edition: 1 }
var after: u8 = 0
var fin: u8 = 0
var g: u8 = 5
var v: u8 = 0
var other: u8 = 0
var kref: K? = none
pool es: E[1]
proc take(k: K?) {
  v = 7
}
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
proc shout() -> u8 {
  emit boom
  return 1
}
proc mk() -> u8 {
  spawn K
  g = 9
  return 1
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
actor N 8x8 {
  a: u8
  x: u8 = doom()
  loop { yield }
}
actor L 8x8 {
  x: u8 = shout()
  loop { yield }
}
actor M 8x8 {
  x: u8 = mk()
  loop { yield }
}
actor E 8x8 {
  on press a {
    BODY
  }
  loop { yield }
}
scene S {
  on boom {
    for e in es {
      kill e
    }
  }
  spawn E in es
  loop {
    if let k = kref {
      v = k.x + 20
    }
    yield
  }
}
start S
"#;

fn killer(body: &str) -> String {
    KILLER.replace("BODY", body)
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_kills_the_spawner_stops_it_with_its_finally() {
    let src = killer(
        "race {
      spawn K
      after = 1
      wait 5
    } with {
      other = 1
      wait 9
    } finally {
      fin = after + 1
    }",
    );
    must_agree("dstop-kill-finally", &src, PRESS);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_kills_the_spawner_stops_a_plain_trail() {
    must_agree("dstop-kill-plain", &killer("spawn K\n    after = 1"), PRESS);
}

#[test]
fn a_default_that_emits_a_killing_event_stops_the_spawner() {
    must_agree("dstop-emit-kill", &killer("spawn L\n    after = 1"), PRESS);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_spawns_a_killer_stops_the_spawner() {
    must_agree("dstop-spawn-kill", &killer("spawn M\n    after = 1"), PRESS);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_proc_whose_spawn_kills_its_caller_stops_both() {
    must_agree("dstop-proc-stmt", &killer("mk()\n    after = 1"), PRESS);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_proc_on_a_right_hand_side_whose_spawn_kills_its_caller_is_not_assigned() {
    must_agree("dstop-proc-rhs", &killer("v = mk()\n    after = 1"), PRESS);
}

/// The statement forms that hold a spawn stop the spawner at their end
/// (04 ▸ 3; ldh-interp exec.rs ▸ run), after what they store.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawn_whose_default_kills_the_spawner_finishes_its_statement() {
    for (name, body) in [
        ("assign", "kref = spawn K\n    after = 1"),
        ("let", "let k = spawn K\n    after = 1"),
        ("else", "spawn K else { other = 1 }\n    after = 1"),
        ("late", "kref = spawn K\n    spawn N(a: 3)\n    after = 1"),
        (
            "if-let",
            "if let k = spawn K {\n      v = 2\n    }\n    after = 1",
        ),
        (
            "if-let-else",
            "if let k = spawn K {\n      v = 2\n    } else {\n      other = 3\n    }\n    after = 1",
        ),
    ] {
        must_agree(&format!("dstop-form-{name}"), &killer(body), PRESS);
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_branch_whose_default_kills_its_slot_stops_the_race() {
    let src = killer(
        "race {
      yield
      other = 1
      wait 9
    } with {
      yield
      spawn K
      after = 1
      wait 5
    } finally {
      fin = other + after + 1
    }",
    );
    must_agree("dstop-race-branch", &src, PRESS);
}

/// A default that kills its own actor: the defaults end there, the spawn
/// completes, and the spawner goes on with the reference reading as dead.
const SELF_KILL: &str = r#"game DefaultSelfKill { target: dmg, edition: 1 }
var after: u8 = 0
var dead: u8 = 0
var runs: u8 = 0
pool zs: Z[2]
proc zap(z: Z) -> u8 {
  kill z
  return 1
}
actor Z 8x8 {
  w: u8 = 4
  x: u8 = zap(self)
  y: u8 = 9
  loop {
    runs += 1
    yield
  }
}
actor Y 8x8 {
  a: u8 = 6
  loop {
    runs += 10
    yield
  }
}
scene S {
  let b = spawn Z in zs
  if let z = b {
    if !z.alive { dead = 1 }
  }
  spawn Y(a: 7)
  after = 1
  wait 1
  spawn Z in zs
  after = 2
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_kills_its_own_actor_ends_the_defaults_and_the_spawner_goes_on() {
    must_agree("dstop-self-kill", SELF_KILL, &ticks(5));
}

/// A default that spawns another kind, into a pool and alone; the kind
/// the default spawns has no other spawn (review rv171 F1), and the nested
/// spawn's own defaults are code.
const SPAWNS: &str = r#"game DefaultSpawns { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
actor Kid 8x8 {
  k: u8 = bump()
  loop {
    seen += k
    yield
  }
}
actor Loner 8x8 {
  loop {
    seen += 100
    yield
  }
}
pool kids: Kid[3]
proc bump() -> u8 {
  n += 1
  return n
}
proc make() -> u8 {
  spawn Kid in kids
  spawn Kid in kids
  spawn Loner
  return 5
}
actor Parent 8x8 {
  p: u8 = make()
  loop { yield }
}
pool ps: Parent[2]
scene S {
  spawn Parent in ps
  wait 2
  spawn Parent in ps
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_spawns_into_a_pool_and_alone_agrees() {
    must_agree("dstop-spawns", SPAWNS, &ticks(8));
}

/// A scene's default spawns a kind nothing else spawns, and a default that
/// fills the pool a later spawn of the same pool finds full.
const SCENE_SPAWNS: &str = r#"game SceneDefaultSpawns { target: dmg, edition: 1 }
var seen: u8 = 0
var full: u8 = 0
actor K 8x8 {
  loop {
    seen += 1
    yield
  }
}
pool ks: K[2]
proc make() -> K? {
  let a = spawn K in ks
  spawn K in ks
  return a
}
scene S {
  kid: K? = make()
  spawn K in ks else {
    full = 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_default_that_spawns_fills_the_pool_the_next_spawn_finds() {
    must_agree("dstop-scene-spawns", SCENE_SPAWNS, &ticks(5));
}

/// A default that emits: the handlers run then, before the later defaults
/// and the arguments.
const EMITS: &str = r#"game DefaultEmits { target: dmg, edition: 1 }
var heard: u8 = 0
var got: u8 = 0
proc shout() -> u8 {
  emit ping
  return heard
}
actor K 8x8 {
  a: u8 = 0
  b: u8 = shout()
  c: u8 = heard + 1
  loop {
    got = b * 10 + c + a * 100
    yield
  }
}
scene S {
  on ping {
    heard += 1
  }
  spawn K(a: 2)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_emits_runs_the_handlers_before_the_later_defaults() {
    must_agree("dstop-emits", EMITS, &ticks(4));
}

/// A default that goes to a scene is D-DEFAULT-NEEDS-TRAIL (question 952
/// (a)): it runs outside every trail, so there is no behavior to agree
/// with. The lowering's refusal by name stays behind the checker as
/// defense in depth, reached only by a tree whose verdict is forced.
const GOES: &str = r#"game DefaultGoes { target: dmg, edition: 1 }
var after: u8 = 0
var in_b: u8 = 0
var go: bool = true
proc leave() -> u8 {
  if go {
    goto B
  }
  return 1
}
actor K 8x8 {
  x: u8 = leave()
  loop { yield }
}
scene A {
  spawn K
  after = 1
  loop { yield }
}
scene B {
  in_b = 1
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_goes_to_a_scene_is_refused_by_the_checker_and_by_name() {
    refused_by_the_checker_and_by_name("dstop-goto.ldh", GOES, "go to a scene");
}

/// A default whose proc suspends (rulings ▸ Hundred-seventeenth round 1;
/// review rv186 F3): a `suspend` issues as the trail it runs on, and a
/// default runs on none. The forced tree once panicked in ldh-gb
/// (lifecycle.rs ▸ kind_sites: the suspend site was numbered for the
/// defaults' routine, which is no script).
const SUSPENDS: &str = r#"game DefaultSuspends { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
proc frz() -> u8 {
  suspend others { a = n }
  return 3
}
actor K 8x8 {
  x: u8 = frz()
  loop {
    n += 1
    yield
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_default_that_suspends_is_refused_by_the_checker_and_by_name() {
    refused_by_the_checker_and_by_name("dstop-suspend.ldh", SUSPENDS, "suspend");
}

/// `source` is D-DEFAULT-NEEDS-TRAIL alone, and with its verdict forced the
/// lowering refuses it by name, the reason holding `what`.
fn refused_by_the_checker_and_by_name(file: &str, source: &str, what: &str) {
    let parses = [ldh_syntax::check(file, source)];
    let mut checked = ldh_check::check(&parses);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(errors, ["D-DEFAULT-NEEDS-TRAIL"]);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    match ldh_lower::lower(&checked) {
        Err(ldh_lower::LowerError::Unsupported { what: why, .. }) => assert!(
            why.contains("a field default whose code can") && why.contains(what),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
}
