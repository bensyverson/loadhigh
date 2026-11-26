//! Review rv155's probes of commit d8072db3 (leaf hHFjRo): the cut's
//! `every N` count at its issue (crates/ldh-gb/src/cut_timers.rs), its
//! lift, the held fade out, the scene start's reset and the display-off
//! armed tick's shortcut to CutBetween, on the ROM against the
//! interpreter. Each probe asserts what the language requires, so a red
//! probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// A `goto` made by a scene handler walked before the main script, in the
/// tick the main script reaches a bare cut. The interpreter's scene start
/// in phase 5 drops the armed cut (lifecycle.rs ▸ start_scene, `cut =
/// None`), so its body never runs; CutSceneStart leaves `wCutBody` set.
const GOTO_BARE: &str = r#"game GotoBare { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var n: u8 = 0
scene One {
  text "ONE" at (1, 1)
  every frame {
    a += 1
    if a == 3 { goto Two }
  }
  wait 2
  n += 100
  cut { n += 1 }
  n += 10
  wait 99
}
scene Two {
  text "TWO" at (1, 1)
  every frame { b += 1 }
  c += 1
  wait 3
  c += 1
  wait 99
}
start One
"#;

#[test]
fn rv155_a_bare_cut_in_a_gotos_tick_is_dropped() {
    must_agree("rv155-goto-bare", GOTO_BARE, &ticks(12));
}

/// The same cut in an actor walked after the scene's `goto`: `wCutRec`
/// points into the slot, which the new scene's start leaves holding no
/// resume, so CutBetween's `rst RST_JPHL` jumps through it.
const GOTO_ACTOR: &str = r#"game GotoActor { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var n: u8 = 0
actor Hero 8x8 {
  wait 2
  n += 100
  cut { n += 1 }
  n += 10
  wait 99
}
scene One {
  text "ONE" at (1, 1)
  every frame {
    a += 1
    if a == 4 { goto Two }
  }
  spawn Hero()
  wait 99
}
scene Two {
  text "TWO" at (1, 1)
  every frame { b += 1 }
  c += 1
  wait 3
  c += 1
  wait 99
}
start One
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_an_actors_bare_cut_in_a_gotos_tick_is_dropped() {
    must_agree("rv155-goto-actor", GOTO_ACTOR, &ticks(12));
}

/// The same with `cut fade 2`: the fade out has begun and the scene
/// start must drop it with the cut (CutSceneStart resets the palette and
/// the fade's way; the cutter's record goes with the scene).
const GOTO_FADED: &str = r#"game GotoFaded { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var n: u8 = 0
scene One {
  text "ONE" at (1, 1)
  every frame {
    a += 1
    if a == 3 { goto Two }
  }
  wait 2
  n += 100
  cut fade 2 { n += 1 }
  n += 10
  wait 99
}
scene Two {
  text "TWO" at (1, 1)
  every frame { b += 1 }
  c += 1
  wait 3
  c += 1
  wait 99
}
start One
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_faded_cut_in_a_gotos_tick_is_dropped() {
    must_agree("rv155-goto-faded", GOTO_FADED, &ticks(14));
}

/// A pooled cutter in a kind spawned into two pools: the cutter at the
/// last slot of the first pool, then (a second program) at the first slot
/// of the second, with an `every 1` and an `every 3` on every slot and an
/// actor of another kind after them with an `every 2`. CutCount finds the
/// cutter's slot by comparing `DE` with each slot of its kind across both
/// groups. Kills a mutant that counts the cutter's own slot, skips the
/// slots after it in the other group, or stops at the group's end.
fn pooled(name: &str, cutter_in_first: bool) -> String {
    let (k1, k2) = if cutter_in_first {
        ("spawn A(k: 1) in p1", "spawn A() in p2")
    } else {
        ("spawn A() in p1", "spawn A(k: 1) in p2")
    };
    format!(
        r#"game {name} {{ target: dmg, edition: 1 }}
var r: u8 = 0
var s3: u8 = 0
var e2: u8 = 0
var n: u8 = 0
actor A 8x8 {{
  k: u8 = 0
  every 1 {{ r += 1 }}
  every 3 {{ s3 += 1 }}
  if k == 1 {{
    wait 2
    cut {{ n = r }}
    wait 2
    cut fade 2 {{ n = s3 }}
    wait 1
    cut {{ n += 1 }}
  }}
  loop {{ yield }}
}}
actor B 8x8 {{
  every 2 {{ e2 += 1 }}
}}
pool p1: A[2]
pool p2: A[2]
scene S {{
  text "HI" at (1, 1)
  spawn A() in p1
  {k1}
  {k2}
  spawn A() in p2
  spawn B()
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_pooled_cutter_at_the_end_of_its_first_pool() {
    must_agree("rv155-pool-last", &pooled("PoolLast", true), &ticks(22));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_pooled_cutter_at_the_start_of_its_second_pool() {
    must_agree("rv155-pool-first", &pooled("PoolFirst", false), &ticks(22));
}

/// Cutters in `on press` handlers with an `every N` handler after them in
/// the same owner: an actor's `on press a` and the scene's `on press b`,
/// pressed at ticks where the timers are at different phases (an `every
/// 2` at 1 when pressed). Kills a mutant of kind_records' `after`: the
/// in-slot trails after the cutting trail counted at the issue, or not.
const HANDLERS: &str = r#"game PressCuts { target: dmg, edition: 1 }
var e2: u8 = 0
var e3: u8 = 0
var s2: u8 = 0
var n: u8 = 0
actor H 8x8 {
  on press a { cut { n += 1 } }
  every 2 { e2 += 1 }
  every 3 { e3 += 1 }
}
scene S {
  text "HI" at (1, 1)
  on press b { cut fade 2 { n += 10 } }
  every 2 { s2 += 1 }
  spawn H()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_cuts_in_press_handlers_before_every_handlers() {
    let input = r#"{"ticks": 34, "keys": [[4, ["a"]], [5, []], [9, ["b"]], [10, []], [17, ["a"]], [18, []], [22, ["b"]], [23, []], [28, ["a"]], [29, []]], "pokes": []}"#;
    must_agree("rv155-press", HANDLERS, input);
}

/// A `suspend others` that ends at its issuer's turn, and a cut issued in
/// the same turn: the suspension's bit is clear at the cut's issue, so
/// CutCount counts the trails after the cutter, which the suspension's
/// issue left uncounted on the ROM. Then a cut issued inside a
/// `suspend others` whose body ends in the tick the cut lifts.
const SUSPEND_THEN_CUT: &str = r#"game SuspThenCut { target: dmg, edition: 1 }
var c: u8 = 0
var e2: u8 = 0
var e3: u8 = 0
var n: u8 = 0
actor T2 8x8 {
  every 2 { e2 += 1 }
}
actor T3 8x8 {
  every 3 { e3 += 1 }
}
scene S {
  text "HI" at (1, 1)
  every 3 { c += 1 }
  spawn T2()
  spawn T3()
  wait 3
  suspend others { wait 2 }
  cut { n = e2 }
  wait 4
  suspend others { wait 1 }
  cut fade 2 { n = e3 }
  wait 3
  suspend others { cut { n += 1 } }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_cut_in_the_turn_a_suspension_ends() {
    must_agree("rv155-susp-then-cut", SUSPEND_THEN_CUT, &ticks(36));
}

/// A cut body that spawns an actor with an `every 2` and an `every 3`
/// (bare and faded): the new slot is not live at the lift, and its
/// first count must fall where the interpreter's does.
const BODY_SPAWNS: &str = r#"game BodySpawnsEvery { target: dmg, edition: 1 }
var e2: u8 = 0
var e3: u8 = 0
var d: u8 = 0
actor T 8x8 {
  every 2 { e2 += 1 }
  every 3 { e3 += 1 }
}
scene S {
  text "HI" at (1, 1)
  every frame { d += 1 }
  wait 2
  cut { spawn T() }
  wait 3
  cut fade 2 { spawn T() }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_cut_body_spawns_an_every_actor() {
    must_agree("rv155-body-spawns", BODY_SPAWNS, &ticks(24));
}

/// The cutter spawns an `every 2` / `every 3` actor in its own turn just
/// before its cut: the slot is not live at the issue (CutCount's live
/// test) and goes live in phase 5 frozen, its first count after the lift.
const SPAWN_THEN_CUT: &str = r#"game SpawnThenCut { target: dmg, edition: 1 }
var e2: u8 = 0
var e3: u8 = 0
var d: u8 = 0
var n: u8 = 0
actor T 8x8 {
  every 2 { e2 += 1 }
  every 3 { e3 += 1 }
}
scene S {
  text "HI" at (1, 1)
  every frame { d += 1 }
  wait 2
  spawn T()
  cut { n = 1 }
  wait 3
  spawn T()
  cut fade 2 { n = 2 }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_a_cutter_spawns_an_every_actor_before_its_cut() {
    must_agree("rv155-spawn-then-cut", SPAWN_THEN_CUT, &ticks(24));
}

/// A tone played across a bare cut in the start scene's display-off first
/// tick (the `.ticked` shortcut straight to CutBetween), and again in the
/// first tick of the scene the body's `goto` starts. Kills a mutant of
/// the shortcut that leaves the sound's frame count where the old path's
/// extra blank frame put it.
const SOUND_FIRST: &str = r#"game SoundFirst { target: dmg, edition: 1 }
sfx long: tone E6 to A6 for 12
var n: u8 = 0
var b: u8 = 0
scene One {
  text "ONE" at (1, 1)
  play long
  cut { n += 1 }
  wait 3
  cut { goto Two }
}
scene Two {
  text "TWO" at (1, 1)
  every frame { b += 1 }
  play long
  cut { n += 10 }
  wait 99
}
start One
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv155_sound_across_first_tick_bare_cuts() {
    must_agree("rv155-sound-first", SOUND_FIRST, &ticks(24));
}
