//! Leaf je3BX1: `match` on the ROM (03 ▸ Unions; 04 §5; patterns.md
//! Errata 105): the scrutinee once, then the arms in order, the first
//! whose pattern matches and whose guard holds running its body, as a
//! compare chain. Built through gbcli and compared with the interpreter
//! tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Every scalar pattern kind in a scene's handler: integer literals and
/// `_` on a `u8`, an `i8` and a `u16`; a binder, with and without a
/// guard; `true` and `false`; a built-in enum's members and a program's
/// own (in a `proc`); a `fn` whose arms return; a binder read after its
/// arm wrote the place the scrutinee read; and tuple patterns on
/// an actor's `pos` and a `v2` parameter, binding one coordinate and
/// testing the other, or binding the whole vector.
const SCALARS: &str = r#"game MatchScalars { target: dmg, edition: 1 }
enum Mood { calm, glad, cross, sad }
var n: u8 = 0
var s: i8 = -3
var w: u16 = 250
var b: bool = false
var d: Dir
var mood: Mood
var a: u8 = 0
var c: u8 = 0
var e: u8 = 0
var f: u8 = 0
var h: u8 = 0
var r: u8 = 0
var t: u8 = 0
var m: u8 = 5
var r2: u8 = 0
var g: u8 = 0
fn grade(x: u8) -> u8 {
  match x {
    0 => { return 10 }
    1 => { return 20 }
    2 => { return 21 }
    y if y > 200 => { return y - 200 }
    _ => { return 0 }
  }
}
proc feel(m: Mood) {
  match m {
    .calm => { h += 1 }
    .glad => { h += 2 }
    .cross => { h += 4 }
    .sad => { h += 8 }
  }
}
proc spot(p: v2) {
  match p {
    (1, y) => { r2 = y as u8 }
    q => { r2 = (q.x + q.y) as u8 }
  }
}
actor Walker 8x8 {
  every frame {
    spot(pos)
    match pos {
      whole if whole.y > 100 => { pos = (whole.x, 0) }
      (0, y) => { r = 1; pos = (1, y + 1) }
      (x, 2) => { r = 2; pos = (x + 1, 0) }
      _ => { r += 3; pos = (0, 2) }
    }
  }
}
scene S {
  spawn Walker()
  every frame {
    match n % 5 {
      0 => { a += 1 }
      1 => { a += 2 }
      3 => { a += 4 }
      _ => { a += 8 }
    }
    match s {
      1 => { c = 1 }
      0 => { c = 2 }
      v if v < 0 => { c = (v + 10) as u8 }
      _ => { c = 9 }
    }
    match w {
      250 => { e = 1 }
      300 => { e = 2 }
      x => { e = (x & 0xFF) as u8 }
    }
    match b {
      true => { f += 1 }
      false => { f += 3 }
    }
    match m {
      0 => { m = 9 }
      x => { m = 0; g = x }
    }
    match d {
      .up => { d = .right }
      .right => { d = .down }
      .down => { d = .left }
      .left => { d = .up }
    }
    feel(mood)
    mood = if n % 2 == 0 { .glad } else { .sad }
    t = grade(n)
    n += 1
    s +%= 1
    w +%= 10
    b = !b
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_scalar_pattern_agrees_with_the_interpreter() {
    must_agree("match-scalars", SCALARS, &ticks(40));
}

/// Arms that wait in a scene's script and in a pooled actor's: a local
/// from before the `match` read in an arm after another arm waited, a
/// binder read in its arm before the arm's wait, a guard that fails on
/// every arm (the `match` does nothing), and a `match` nested in an arm.
const WAITS: &str = r#"game MatchWaits { target: dmg, edition: 1 }
var n: u8 = 0
var q: u8 = 0
var z: u8 = 0
var o: u8 = 0
actor Hopper 8x8 {
  hops: u8 = 0
  loop {
    match hops % 4 {
      0 => { wait 3; hops += 1 }
      k if k == 1 => { pos.x += k as px; hops += 1; yield }
      _ => {
        match pos.x {
          0 => { pos.y += 1 }
          _ => { pos.y += 2 }
        }
        hops += 1
      }
    }
    yield
  }
}
pool hoppers: Hopper[2]
scene S {
  spawn Hopper() in hoppers
  every frame { n += 1 }
  loop {
    let step = n % 4
    match n % 3 {
      0 => { wait 2; q +%= 1 }
      1 => { q +%= step }
      m => { z = m; yield; q +%= 100 }
    }
    match n {
      x if x > 250 => { o = 1 }
      x if x == 255 => { o = 2 }
    }
    if n == 5 { spawn Hopper(pos: (4, 0)) in hoppers }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_arms_that_wait_agree_with_the_interpreter() {
    must_agree("match-waits", WAITS, &ticks(60));
}

/// `match` in procs and fns, whose binders live in the frame: a binder
/// read after a call that reuses the temporaries, a guard that calls a
/// `fn`, a `fn` with a `match` called from another `fn`'s arm, a `u16`
/// scrutinee, and a task whose arm reads its binder after a wait.
const FRAMED: &str = r#"game MatchFramed { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u16 = 0
var tk: u8 = 0
fn double(x: u8) -> u8 { return x *% 2 }
fn grade(x: u8) -> u8 {
  match x {
    0 => { return 3 }
    _ => { return 4 }
  }
}
fn pick(x: u8) -> u8 {
  match x % 4 {
    0 => { return 1 }
    y if double(y) > 4 => { return double(y) + y }
    y => { return double(y) + grade(0) }
  }
}
fn wide(x: u16) -> u16 {
  match x {
    0 => { return 7 }
    1000 => { return 9 }
    v => { return v / 2 }
  }
}
proc tally(x: u8) {
  match x % 3 {
    0 => { a += 1 }
    y => {
      b += double(y)
      b += y
    }
  }
}
task twice(x: u8) {
  match x % 2 {
    y if y == 0 => { wait 2; tk += y + 1 }
    _ => { tk += 10 }
  }
}
scene S {
  every frame {
    a += pick(n)
    tally(n)
    c = wide(c + 999)
    n += 1
  }
  loop {
    await twice(n)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_match_in_procs_fns_and_tasks_agrees_with_the_interpreter() {
    must_agree("match-framed", FRAMED, &ticks(40));
}

/// The music app's `match` forms (crates/ldh-interp/tests/it/music_app
/// /music.ldh, `show`, `wear` and `wear_lead`): an enum field of a record
/// parameter mapped to another enum, member by member, and a row number's
/// low bits choosing which proc to call.
const MUSIC: &str = r#"game MatchMusic { target: dmg, edition: 1 }
enum Trick { plain, arp, echo, swing, bend, sync }
enum Look { plain, shades, phones, bowtie, feather, patch }
record Part { timbre: u8, trick: Trick }
record Lead { hat: u8, trick: Look }
record Bass { hat: u8, trick: Look }
var lead: Lead = Lead(hat: 0, trick: .plain)
var bass: Bass = Bass(hat: 0, trick: .plain)
var n: u8 = 0
var shown: u8 = 0
proc wear_lead(pt: Part) {
  lead.hat = min(pt.timbre, 2)
  match pt.trick {
    .plain => { lead.trick = .plain }
    .arp => { lead.trick = .shades }
    .echo => { lead.trick = .phones }
    .swing => { lead.trick = .bowtie }
    .bend => { lead.trick = .feather }
    .sync => { lead.trick = .patch }
  }
}
proc wear_bass(pt: Part) {
  bass.hat = min(pt.timbre, 3)
  match pt.trick {
    .plain => { bass.trick = .plain }
    .arp => { bass.trick = .shades }
    .echo => { bass.trick = .phones }
    .swing => { bass.trick = .bowtie }
    .bend => { bass.trick = .feather }
    .sync => { bass.trick = .patch }
  }
}
proc wear(i: u8, pt: Part) {
  match i & 3 {
    0 => { wear_lead(pt) }
    1 => { wear_bass(pt) }
    2 => { shown += 1 }
    _ => { shown += 2 }
  }
}
scene S {
  every frame {
    wear(n, Part(timbre: n, trick: min(n % 7, 5) as Trick))
    n += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_music_apps_match_forms_agree_with_the_interpreter() {
    must_agree("match-music", MUSIC, &ticks(30));
}

/// A `Dir` var started at a member other than the first (`.left`) and a
/// program enum's, each stepped through its members by a `match`: the
/// start value folds to the member's index, as an enum member's does.
const DIR_START: &str = r#"game MatchDirStart { target: dmg, edition: 1 }
enum Mood { calm, glad, cross }
var d: Dir = .left
var mood: Mood = .cross
var a: u8 = 0
scene S {
  every frame {
    match d {
      .up => { a += 1; d = .right }
      .right => { a += 2; d = .down }
      .down => { a += 4; d = .left }
      .left => { a += 8; d = .up }
    }
    match mood {
      .calm => { mood = .glad }
      .glad => { mood = .cross }
      .cross => { mood = .calm }
    }
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_dir_var_started_at_a_member_agrees_with_the_interpreter() {
    must_agree("match-dir-start", DIR_START, &ticks(12));
}
