//! Review rv153's probes of commit c367c3b2 (leaf qSWJH8): `cut [fade N]
//! { body }` on the ROM against the interpreter (crates/ldh-interp/src/
//! cut.rs), at the edges cuts.rs does not reach: `every N` timers the
//! cut freezes, in the scene, in actors and in other slots of the
//! cutter's pool; fades of 1 and 5; a cut in the new scene's first ticks
//! after a body's `goto`, and the scene after that; two owners reaching
//! a cut in one tick; a cut inside `suspend others` and in handlers; a
//! body that kills, spawns, breaks or starts its scene again. Each probe
//! asserts what the language requires, so a red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A cut in an `every 4` handler (whose body must not wait on the ROM,
/// model.rs ▸ trail) and in an `every frame` handler: each builds and
/// agrees, or is refused by name, never built with a timer shared by the
/// trigger and the cut's waits.
#[test]
fn rv153_a_cut_in_an_every_handler_is_refused_or_agrees() {
    let every_n = r#"game EveryCut { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
scene S {
  text "HI" at (1, 1)
  every frame { a += 1 }
  every 4 { cut { n += 1 } }
}
start S
"#;
    agrees_or_is_refused(
        "rv153-every-cut",
        every_n,
        &ticks(20),
        "`every N` whose body waits",
    );
    let every_frame = r#"game FrameCut { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
scene S {
  text "HI" at (1, 1)
  every frame { a += 1 }
  every frame {
    if a == 3 { cut fade 2 { n += 1 } }
  }
}
start S
"#;
    agrees_or_is_refused("rv153-frame-cut", every_frame, &ticks(20), "cut");
}

/// `every 2`, `every 3` and `every 5` handlers in actors walked after the
/// cutting scene, and an `every 3` in the scene itself, each counting
/// its firings; two cuts, bare and `fade 2`, at ticks where the timers
/// are at different phases. 04 ▸ 3 counts `every N` down in phase 2,
/// before the walk, so in the tick a cut is reached an owner walked after
/// the cutter has already counted (scheduler.rs ▸ logic).
const EVERY_AFTER: &str = r#"game EveryAfter { target: dmg, edition: 1 }
var e2: u8 = 0
var e3: u8 = 0
var e5: u8 = 0
var c: u8 = 0
var n: u8 = 0
actor T2 8x8 {
  every 2 { e2 += 1 }
}
actor T3 8x8 {
  every 3 { e3 += 1 }
}
actor T5 8x8 {
  every 5 { e5 += 1 }
}
scene S {
  text "HI" at (1, 1)
  every 3 { c += 1 }
  spawn T2()
  spawn T3()
  spawn T5()
  wait 2
  cut { n = e3 }
  wait 3
  cut fade 2 { n = e5 }
  wait 1
  cut { n += 1 }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_every_timers_walked_after_the_cutter() {
    must_agree("rv153-every-after", EVERY_AFTER, &ticks(30));
}

/// The same timers walked before the cutter: the cutting actor is
/// spawned last, so the scene and the other actors come first in the
/// walk. Kills a mutant without CutLift's `every N` compensation, or
/// with it applied to timers the site does not freeze.
const EVERY_BEFORE: &str = r#"game EveryBefore { target: dmg, edition: 1 }
var e2: u8 = 0
var e3: u8 = 0
var c: u8 = 0
var n: u8 = 0
actor T2 8x8 {
  every 2 { e2 += 1 }
}
actor T3 8x8 {
  every 3 { e3 += 1 }
}
actor Cutter 8x8 {
  wait 2
  cut { n = e3 }
  wait 3
  cut fade 2 { n = e2 }
  wait 1
  cut { n += 1 }
  wait 999
}
scene S {
  text "HI" at (1, 1)
  every 3 { c += 1 }
  spawn T2()
  spawn T3()
  spawn Cutter()
  wait 999
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_every_timers_walked_before_the_cutter() {
    must_agree("rv153-every-before", EVERY_BEFORE, &ticks(30));
}

/// A pooled cutter whose pool mates, one slot before it and one after,
/// each have an `every 3` (CutLift's slotted timers; the author's
/// uncovered case).
const EVERY_POOLED: &str = r#"game EveryPooled { target: dmg, edition: 1 }
var ran: u8 = 0
var n: u8 = 0
actor A 8x8 {
  k: u8 = 0
  hits: u8 = 0
  every 3 {
    ran += 1
    hits += 1
  }
  if k == 1 {
    wait 2
    cut fade 4 { n = ran }
    n += 100
  }
  loop { yield }
}
pool as_: A[3]
scene S {
  text "HI" at (1, 1)
  spawn A() in as_
  spawn A(k: 1) in as_
  spawn A() in as_
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_every_timers_in_the_cutters_pool() {
    must_agree("rv153-every-pooled", EVERY_POOLED, &ticks(24));
}

/// `cut fade 1` and `cut fade 5` (N not a multiple of 2 or 4), the
/// latter going to a scene with an `every 2` and an `every frame`
/// counting through its fade-in freeze. Kills a mutant that freezes
/// N - 1 or N + 1 fade-in ticks, or lifts a `fade 1` cut a tick off.
const FADES: &str = r#"game Fades { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var e: u8 = 0
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  every frame { a += 1 }
  wait 2
  cut fade 1 { m = a }
  wait 2
  cut fade 5 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every frame { b += 1 }
  every 2 { e += 1 }
  wait 3
  m += 10
  wait 99
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_fades_of_one_and_five() {
    must_agree("rv153-fades", FADES, &ticks(32));
}

/// A `cut fade 2` reached in the display-off first tick of a scene a
/// cut's `goto` handed a fade-in of 5 (04 §7 ▸ A `goto` in a cut body):
/// the interpreter keeps the new cut's timeline in ticks (armed at T + 2,
/// its body before T + 3, cut.rs ▸ Cutting::armed) through the fade-in
/// freeze, while the ROM's fade-out `wait 2` counts only the cutter's
/// turns, which the freeze skips (cut.asm ▸ CutTick).
const FIRST_TICK: &str = r#"game FirstTick { target: dmg, edition: 1 }
var b: u8 = 0
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 5 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every frame { b += 1 }
  cut fade 2 { m = b }
  m += 10
  wait 99
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_faded_cut_in_the_first_tick_of_a_faded_in_scene() {
    must_agree("rv153-first-tick", FIRST_TICK, &ticks(30));
}

/// The same with a bare cut in the new scene's first tick: its body runs
/// before the freeze, and its lift falls inside it.
const FIRST_TICK_BARE: &str = r#"game FirstTickBare { target: dmg, edition: 1 }
var b: u8 = 0
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 5 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every frame { b += 1 }
  cut { m = b }
  m += 10
  wait 99
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_bare_cut_in_the_first_tick_of_a_faded_in_scene() {
    must_agree("rv153-first-bare", FIRST_TICK_BARE, &ticks(30));
}

/// A bare cut's `goto` (no fade-in), the new scene cutting again in its
/// first tick with a bare cut that goes back.
const BARE_GOTO: &str = r#"game BareGoto { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var g: u8 = 0
scene One {
  text "ONE" at (1, 1)
  every frame { a += 1 }
  wait 1
  cut { goto Two }
}
scene Two {
  text "TWO" at (1, 1)
  every frame { b += 1 }
  g += 1
  cut {
    if g < 3 { goto One }
  }
  wait 99
}
start One
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_bare_gotos_back_and_forth_from_first_ticks() {
    must_agree("rv153-bare-goto", BARE_GOTO, &ticks(24));
}

/// Two actors reach a bare cut in the same tick: the first in walk order
/// issues, the second is frozen before its turn and reaches its cut at
/// its first turn after the lift (rulings ▸ Fifteenth round 3). A third
/// actor's `cut fade 2` later, and a fourth cut inside `suspend others`.
/// (A `when` handler's cut cannot be probed: the backend lowers no
/// `when` yet.)
const TWO: &str = r#"game TwoCuts { target: dmg, edition: 1 }
var n: u8 = 0
var x: u8 = 0
var t: u8 = 0
actor A 8x8 {
  wait 2
  cut { n += 1 }
  x += 1
  wait 99
}
actor B 8x8 {
  wait 2
  cut { n += 10 }
  x += 10
  wait 99
}
actor C 8x8 {
  wait 8
  cut fade 2 { n += 100 }
  x += 100
  wait 99
}
scene S {
  text "HI" at (1, 1)
  every frame { t += 1 }
  spawn A()
  spawn B()
  spawn C()
  wait 14
  suspend others {
    cut { n += 1 }
    wait 2
  }
  x += 1
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_two_cuts_in_one_tick_a_later_one_and_one_under_suspend() {
    must_agree("rv153-two", TWO, &ticks(28));
}

/// A cut whose body kills its own actor (its trail ends in the body, the
/// lift still due N ticks on), with another actor counting through it.
/// (A body's `kill` of another actor cannot be probed: the backend
/// lowers none yet.)
const KILLS: &str = r#"game Kills { target: dmg, edition: 1 }
var d: u8 = 0
var n: u8 = 0
var after: u8 = 0
actor Ticker 8x8 {
  every frame { d += 1 }
}
actor Self 8x8 {
  wait 6
  cut fade 2 {
    n += 1
    kill
  }
  after = 99
}
scene S {
  text "HI" at (1, 1)
  every frame { after += 1 }
  spawn Ticker()
  spawn Self()
  wait 2
  cut { n += 5 }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_cut_bodies_that_kill() {
    must_agree("rv153-kills", KILLS, &ticks(20));
}

/// A cut body that leaves its enclosing loop with `break` (and one that
/// takes `continue`): the trail's resume tick is still T + 2N (04 §7 ▸
/// `cut`), so the code after the loop must not run between ticks.
const BREAK: &str = r#"game CutBreak { target: dmg, edition: 1 }
var n: u8 = 0
var x: u8 = 0
var y: u8 = 0
scene S {
  text "HI" at (1, 1)
  every frame { x += 1 }
  loop {
    wait 1
    cut fade 2 {
      n += 1
      if n == 1 { continue }
      if n == 2 { break }
    }
    y += 1
  }
  n += 10
  wait 99
}
start S
"#;

/// Refused by the checker since the fix (08 ▸ D-BREAK-OUTSIDE-LOOP's third
/// wording): the body is a proc body, with no loop outside it. Before it,
/// the interpreter ended the body and the ROM left the loop.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_cut_body_that_breaks_or_continues() {
    let parses = vec![ldh_syntax::check("rv153-break.ldh", BREAK)];
    let codes: Vec<&str> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect();
    assert_eq!(codes, ["D-BREAK-OUTSIDE-LOOP", "D-BREAK-OUTSIDE-LOOP"]);
}

/// A cut body that spawns an actor, which counts each tick it runs, and
/// plays a sound: when the new member first runs.
const SPAWNS: &str = r#"game CutSpawns { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
var n: u8 = 0
var d: u8 = 0
actor Ticker 8x8 {
  every frame { d += 1 }
}
scene S {
  text "HI" at (1, 1)
  wait 2
  cut fade 2 {
    spawn Ticker()
    play blip
    n = 1
  }
  cut { spawn Ticker() }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_cut_body_that_spawns() {
    must_agree("rv153-spawns", SPAWNS, &ticks(20));
}

/// A cut's `goto` hands a fade-in of 4 to a scene that goes on at once,
/// in its first tick, to a third: the fade-in belongs to the scene it was
/// handed to, and a later start drops it (lifecycle.rs ▸ start_scene,
/// review rv97 F3), so the third scene runs from its first tick.
const HANDED_ON: &str = r#"game HandedOn { target: dmg, edition: 1 }
var b: u8 = 0
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 4 { goto Mid }
}
scene Mid {
  text "MID" at (1, 1)
  m += 1
  goto End
}
scene End {
  text "END" at (1, 1)
  every frame { b += 1 }
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_fade_in_is_dropped_by_the_next_scene_start() {
    must_agree("rv153-handed-on", HANDED_ON, &ticks(24));
}

/// A faded cut whose body starts its own scene again, twice: the scene
/// start clears the site's `wSuspend` bit (lifecycle.rs), so the scene's
/// trails, frozen by that same site, run again. Kills a mutant that
/// leaves the bit set across the start.
const AGAIN: &str = r#"game Again { target: dmg, edition: 1 }
var a: u8 = 0
var r: u8 = 0
scene S {
  text "S" at (1, 1)
  every frame { a += 1 }
  wait 2
  r += 1
  if r < 3 {
    cut fade 2 { goto S }
  }
  wait 99
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv153_a_cut_that_starts_its_scene_again() {
    must_agree("rv153-again", AGAIN, &ticks(30));
}
