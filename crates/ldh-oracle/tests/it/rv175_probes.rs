//! Review rv175's probes of commits 1f1fe11f (window segments, `clear`,
//! `allow tear`), 00698179 (a spawn as a value, event payloads, named
//! rand streams, a pool's count and first) and c07f8f12 (sheets in their
//! art's shades): small programs built through gbcli and compared with
//! the interpreter. Each probe asserts what the language requires, so a
//! red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};
use crate::window_screens::screen_differences;

fn screens_agree(name: &str, source: &str, at: &[u32]) {
    for &t in at {
        let Some(d) = screen_differences(&format!("rv175-{name}-{t}"), source, t) else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

/// A spawn's reference kept in a local across a wait, its actor killed
/// and its slot taken by a later spawn: the interpreter reads `none`
/// (04 ▸ Lifecycle, generations), so `y` is 1 and `z` stays 0.
const LOCAL_REUSED: &str = r#"game SpvLocalReused { target: dmg, edition: 1 }
var y: u8 = 0
var z: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  wait 2
  kill
}
pool fs: F[1]
scene S {
  let a = spawn F(hp: 7) in fs
  wait 4
  spawn F(hp: 3) in fs
  yield
  if a == none { y = 1 }
  if let p = a { z = p.hp }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_spawn_local_across_a_wait_reads_none_after_its_slot_is_reused() {
    must_agree("rv175-spv-local-reused", LOCAL_REUSED, &ticks(10));
}

/// The same with the slot freed and not reused.
const LOCAL_FREED: &str = r#"game SpvLocalFreed { target: dmg, edition: 1 }
var y: u8 = 0
var z: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  wait 2
  kill
}
pool fs: F[1]
scene S {
  let a = spawn F(hp: 7) in fs
  wait 4
  if a == none { y = 1 }
  if let p = a { z = p.hp }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_spawn_local_across_a_wait_reads_none_after_its_actor_dies() {
    must_agree("rv175-spv-local-freed", LOCAL_FREED, &ticks(8));
}

/// A handler reads its binders after an `emit` whose handler binds its
/// own payload (and keeps a `let`): the binders' temporaries must survive
/// the nested handler.
const BINDER_AFTER_EMIT: &str = r#"game PayAfterEmit { target: dmg, edition: 1 }
event Hit(n: u8, m: u8)
event Echo(k: u8, j: u8)
var got: u8 = 0
var e: u8 = 0
var t: u8 = 0
scene S {
  on Hit(n, m) {
    emit Echo(n + 1, m + 2)
    got = n + m
  }
  on Echo(k, j) {
    let q = k * 2
    e = q + j
  }
  loop {
    t += 1
    emit Hit(t, 3)
    yield
  }
}
start S
"#;

#[test]
fn rv175_a_binder_read_after_a_nested_emit_agrees() {
    must_agree("rv175-pay-after-emit", BINDER_AFTER_EMIT, &ticks(5));
}

/// The same, each handler a pool member's: Hit's dispatch walks the pool
/// and each member's handler emits Echo, whose dispatch walks the same
/// pool.
const NESTED_POOL: &str = r#"game PayNestedPool { target: dmg, edition: 1 }
event Hit(n: u8)
event Echo(k: u8)
var t: u8 = 0
actor M 8x8 {
  id: u8 = 0
  hits: u8 = 0
  echoes: u8 = 0
  on Hit(n) {
    emit Echo(n + id)
    hits = hits + n
  }
  on Echo(k) {
    echoes = echoes + k
  }
  loop { yield }
}
pool ms: M[3]
scene S {
  spawn M(id: 10) in ms
  spawn M(id: 20) in ms
  spawn M(id: 30) in ms
  loop {
    t += 1
    emit Hit(t)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_nested_dispatch_over_one_pool_with_payloads_agrees() {
    must_agree("rv175-pay-nested-pool", NESTED_POOL, &ticks(3));
}

/// Wider payloads: a `u16`, an `i8` and a record.
const WIDE: &str = r#"game PayWide { target: dmg, edition: 1 }
record P { a: u8, b: u16 }
event Big(w: u16, s: i8, p: P)
var ws: u16 = 0
var ss: i8 = 0
var pa: u8 = 0
var pb: u16 = 0
var t: u16 = 250
scene S {
  on Big(w, s, p) {
    ws = w
    ss = s
    pa = p.a
    pb = p.b
  }
  loop {
    t += 3
    emit Big(t, -5, P(a: 9, b: t + 1000))
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_wide_payloads_agree() {
    must_agree("rv175-pay-wide", WIDE, &ticks(5));
}

/// A named stream drawn in two scenes, across a `goto` and a restart of
/// the same scene: its state is the game's, never re-seeded.
const STREAM_SCENES: &str = r#"game StreamScenes { target: dmg, edition: 1 }
rng bag seeded 7
rng dice seeded 300
var a: u8 = 0
var b: u8 = 0
var n: u8 = 0
scene S {
  a = bag.rand(0, 255)
  b = dice.rand(1, 6)
  n += 1
  yield
  if n < 3 { goto S }
  goto T
}
scene T {
  loop {
    a = bag.rand(0, 255)
    yield
    b = dice.rand(0, 99)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_named_streams_across_scene_changes_agree() {
    must_agree("rv175-streams-scenes", STREAM_SCENES, &ticks(14));
}

/// A named stream drawn by pool members' handlers and scripts.
const STREAM_ACTORS: &str = r#"game StreamActors { target: dmg, edition: 1 }
rng bag seeded 4242
event Go
var sum: u8 = 0
actor M 8x8 {
  v: u8 = 0
  on Go { v = bag.rand(0, 15) }
  loop {
    let r = bag.rand(0, 3)
    sum = sum + r
    yield
  }
}
pool ms: M[2]
scene S {
  spawn M in ms
  spawn M in ms
  loop {
    emit Go
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_named_stream_drawn_by_actors_agrees() {
    must_agree("rv175-streams-actors", STREAM_ACTORS, &ticks(6));
}

/// Two scenes with different window segments: a bottom HUD, then a
/// `goto` to a scene with a top HUD and an overlay. The new scene's
/// splits, not the old one's, must show from its first frame.
const WINDOW_GOTO: &str = r#"game WinGoto { target: dmg, edition: 1 }
scene A {
  hud bottom 2
  text "F16AB" at (1, 16) on fixed
  text "F17CD" at (1, 17) on fixed
  text "B3XYZ" at (6, 3) on bg
  text "B9XYZ" at (6, 9) on bg
  wait 2
  goto B
}
scene B {
  hud top 1 overlay 9..10
  text "G0AB" at (1, 0) on fixed
  text "G9AB" at (1, 9) on fixed
  text "C5XYZ" at (6, 5) on bg
  text "C16XY" at (6, 16) on bg
  loop { yield }
}
start A
"#;

/// Red: the ROM shows A's bottom-HUD row 16 (the window map's row 0) in
/// B's top HUD where B's text does not cover it (col 5, the `B` of
/// "F16AB"); the interpreter keeps the fixed layer by screen row, so A's
/// row 16 is not B's row 0 there (question 917).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_goto_between_scenes_of_different_windows_shows_as_the_interpreters() {
    screens_agree("win-goto", WINDOW_GOTO, &[4, 5, 7]);
}

/// The same with B's fixed rows covering what A left in the window map's
/// rows: the new scene's splits show as the interpreter's (the control
/// for the probe above: the split tables themselves agree).
const WINDOW_GOTO_COVERED: &str = r#"game WinGotoCovered { target: dmg, edition: 1 }
scene A {
  hud bottom 2
  text "F16AB" at (1, 16) on fixed
  text "F17CD" at (1, 17) on fixed
  text "B3XYZ" at (6, 3) on bg
  text "B9XYZ" at (6, 9) on bg
  wait 2
  goto B
}
scene B {
  hud top 1 overlay 9..10
  text "G0ABC" at (1, 0) on fixed
  text "G9ABC" at (1, 9) on fixed
  text "C5XYZ" at (6, 5) on bg
  text "C16XY" at (6, 16) on bg
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_goto_between_scenes_of_different_windows_covered_shows_as_the_interpreters() {
    screens_agree("win-goto-covered", WINDOW_GOTO_COVERED, &[4, 5, 7]);
}

/// The frame of the seamless `goto`'s tick: the interpreter draws the
/// running scene's fixed rows, B's, over what A left in the window map's
/// rows (question 917 (a)), and the ROM adopts B's split table with that
/// frame (draw65, for review rv175 F1). ldh-oracle shoots the ROM a frame
/// later, the next tick's frame, so B waits a tick before it writes:
/// that frame then shows what the goto tick's did. (As first written, B
/// wrote in its first tick, which the later shot showed and the
/// interpreter's frame did not, so the probe read a harness offset as
/// the ROM's.)
const SEAMLESS_COVERED: &str = r#"game WinSeamlessCovered { target: dmg, edition: 1 }
scene A {
  hud bottom 2
  text "F16AB" at (1, 16) on fixed
  text "F17CD" at (1, 17) on fixed
  text "B3XYZ" at (6, 3) on bg
  text "B9XYZ" at (6, 9) on bg
  wait 2
  goto B seamless
}
scene B {
  hud top 1 overlay 9..10
  wait 1
  text "G0ABC" at (1, 0) on fixed
  text "G9ABC" at (1, 9) on fixed
  text "C5XYZ" at (6, 5) on bg
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_the_seamless_gotos_last_old_frame_shows_the_old_scenes_window() {
    screens_agree("win-seamless-covered", SEAMLESS_COVERED, &[3]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_after_a_seamless_goto_covered_the_new_window_shows_as_the_interpreters() {
    screens_agree("win-seamless-covered-later", SEAMLESS_COVERED, &[5, 7]);
}

/// The same under `goto … seamless`, where no display-off gap separates
/// the scenes' window tables.
const WINDOW_SEAMLESS: &str = r#"game WinSeamless { target: dmg, edition: 1 }
scene A {
  hud bottom 2
  text "F16AB" at (1, 16) on fixed
  text "F17CD" at (1, 17) on fixed
  text "B3XYZ" at (6, 3) on bg
  text "B9XYZ" at (6, 9) on bg
  wait 2
  goto B seamless
}
scene B {
  hud top 1 overlay 9..10
  wait 1
  text "G0AB" at (1, 0) on fixed
  text "G9AB" at (1, 9) on fixed
  text "C5XYZ" at (6, 5) on bg
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_seamless_goto_between_scenes_of_different_windows_shows_as_the_interpreters()
{
    screens_agree("win-seamless", WINDOW_SEAMLESS, &[3]);
}

/// The frames after it, once the new scene publishes (question 917 (a):
/// a seamless start blanks nothing, so A's window rows show where B's
/// text does not cover them, on both executors).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_after_a_seamless_goto_the_new_windows_show_as_the_interpreters() {
    screens_agree("win-seamless-later", WINDOW_SEAMLESS, &[5, 7]);
}

/// From a scene with a window to one with none: the window must be off.
const WINDOW_TO_NONE: &str = r#"game WinToNone { target: dmg, edition: 1 }
scene A {
  hud top 2
  text "F0AB" at (1, 0) on fixed
  text "F1CD" at (1, 1) on fixed
  wait 2
  goto B
}
scene B {
  text "C0XYZ" at (6, 0) on bg
  text "C1XYZ" at (6, 1) on bg
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_goto_to_a_scene_with_no_window_shows_as_the_interpreters() {
    screens_agree("win-none", WINDOW_TO_NONE, &[4, 6]);
}

/// A spawn's reference into a `recycle` pool, kept in a `var`, its
/// member recycled by a later spawn: it reads `none` (the recycle kills
/// the oldest member), on both sides.
const RECYCLED: &str = r#"game SpvRecycled { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 0
  loop { yield }
}
pool ks: K[1] recycle
var r: K? = none
var y: u8 = 0
var z: u8 = 0
var w: u8 = 0
scene S {
  r = spawn K(hp: 5) in ks
  yield
  spawn K(hp: 6) in ks
  yield
  yield
  if r == none { y = 1 }
  if let p = r { z = p.hp }
  for k in ks { w = k.hp }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_a_spawns_reference_reads_none_after_a_recycle() {
    must_agree("rv175-spv-recycled", RECYCLED, &ticks(6));
}

/// `count` and `first` read in the tick a member is killed, before
/// phase 5 frees it, and after.
const KILLED_SAME_TICK: &str = r#"game PoolKilledTick { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[3]
var c0: u8 = 9
var c1: u8 = 9
var c2: u8 = 9
var f1: u8 = 0
var f2: u8 = 0
scene S {
  spawn Rock(id: 1) in rocks
  spawn Rock(id: 2) in rocks
  yield
  c0 = rocks.count
  if let r = rocks.first { kill r }
  c1 = rocks.count
  if let r = rocks.first { f1 = r.id }
  yield
  c2 = rocks.count
  if let r = rocks.first { f2 = r.id }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv175_count_and_first_in_a_kills_tick_agree() {
    must_agree("rv175-pool-killed-tick", KILLED_SAME_TICK, &ticks(5));
}
