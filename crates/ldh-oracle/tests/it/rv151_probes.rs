//! Review rv151's probes of commit 10ffeff2 (the fixes for reviews rv147,
//! rv148 and rv149): alias.rs's copy rule, waits.rs's call rule, the hT7
//! guard and the camera's write queue, each built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// `a += await t(a)` inside a `repeat`: the checker accepts an `await` as
/// a compound assignment's operand, and its value is not an `Await` at
/// the top of the `Assign`, so waits.rs may count the body as never
/// waiting and keep the repeat's counter in a temporary across the wait.
/// Green: the lowering refuses the expression by name today; the probe
/// fails if that refusal is lifted while the wait goes uncounted.
const COMPOUND_AWAIT: &str = r#"game Rv151Ca { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
task t(x: u8) -> u8 {
  wait 2
  return x + 1
}
scene S {
  repeat 3 {
    a += await t(a)
    b += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_compound_await_in_a_repeat() {
    agrees_or_is_refused(
        "rv151-ca",
        COMPOUND_AWAIT,
        &ticks(20),
        "does not lower an `await` as a value",
    );
}

/// A record `var` passed by value to a task that writes it before it
/// reads its parameter: the checker's by-value exclusivity does not reach
/// a task call (`await t(stats)` checks clean), so the interpreter's copy
/// and the ROM's argument must agree.
const TASK_BY_VALUE: &str = r#"game Rv151Tv { target: dmg, edition: 1 }
record Stats { hp: u8, mp: u8 }
var stats: Stats = Stats(hp: 3, mp: 1)
var seen: u8 = 0
var seen2: u8 = 0
task t(r: Stats) {
  stats.hp = 9
  seen2 = r.hp
  wait 1
  seen = r.hp
}
scene S {
  await t(stats)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_a_var_passed_by_value_to_a_task_that_writes_it() {
    must_agree("rv151-tv", TASK_BY_VALUE, &ticks(6));
}

/// The camera passed by value to a task that writes it, as above.
const TASK_CAMERA: &str = r#"game Rv151Tc { target: dmg, edition: 1 }
var seen: px = 0
var seen2: px = 0
task t(v: v2) {
  camera.x = 5
  seen2 = v.x
  wait 1
  seen = v.x
}
scene S {
  camera = (2, 0)
  await t(camera)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_the_camera_passed_by_value_to_a_task_that_writes_it() {
    must_agree("rv151-tc", TASK_CAMERA, &ticks(6));
}

/// waits.rs now counts a call as never waiting, so a `repeat` around one
/// keeps its counter in a temporary across the call, and a `while` keeps
/// its locals: the callee here is too big for ldh-opt's inline pass (so
/// the call stays, and saves `live_temps`), runs its own `repeat` over
/// the same temporaries, and is called from a `repeat`, a `while` and an
/// `every 2`. Green; kills the mutant `live_temps` = the `let`s only.
const CALL_IN_LOOPS: &str = r#"game Rv151Cl { target: dmg, edition: 1 }
var n: u16 = 0
var m: u16 = 0
var e: u8 = 0
fn churn(x: u8, y: u8) -> u16 {
  var t: u16 = 0
  repeat x {
    let a = (x as u16) * 3 + (y as u16)
    let b = a + (t >> 1)
    if b % 2 == 0 { t += b } else { t += a + 1 }
    t +%= (y as u16) * 2
  }
  return t
}
scene S {
  every frame {
    repeat 3 {
      let k = 2
      n +%= churn(k, 5)
      n +%= k as u16
    }
    var i: u8 = 0
    let base: u16 = 7
    while i < 2 max 2 {
      m +%= churn(i + 1, 1) + base
      i += 1
    }
  }
  every 2 {
    e +%= churn(1, 0) as u8
  }
}
start S
"#;

#[test]
fn rv151_a_call_in_a_repeat_a_while_and_an_every() {
    must_agree("rv151-cl", CALL_IN_LOOPS, &ticks(8));
}

/// A by-value `v2` argument (the camera, and a `var`) whose place the
/// callee changes through an `emit`: the handler writes it, then the
/// callee reads its parameter. The checker accepts both calls, so the
/// interpreter's copy and the ROM's address must agree. The proc is placed
/// in its caller (question 908 (a)), which copies such an argument into
/// the frame when the proc can run other code (placed.rs ▸ runs_code).
const EMIT_WRITES_ARG: &str = r#"game Rv151Ew { target: dmg, edition: 1 }
event Bump
var seen: px = 0
var g: v2 = (1, 2)
var gs: px = 0
proc look(v: v2) {
  emit Bump
  seen = v.x
}
proc lookg(v: v2) {
  emit Bump
  gs = v.x
}
scene S {
  camera = (2, 0)
  on Bump {
    camera.x = 9
    g.x = 9
  }
  every frame {
    look(camera)
    lookg(g)
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_an_emit_in_the_callee_writes_a_by_value_argument() {
    must_agree("rv151-ew", EMIT_WRITES_ARG, &ticks(4));
}

/// alias.rs ▸ same_shape exempts a copy whose source leaves are "one
/// place's" by their offsets, but a construction of separate places can
/// line up so: `a` and `v` are adjacent `var`s, so `V(x: a, y: v.x)`'s
/// leaves sit at `v`'s offsets less one, and the copy writes `v.x` before
/// it reads it as `v.y`'s source. The interpreter gives v = (7, 1); the
/// exempted copy gives (7, 7). The same for `w += (q, w.x)` with `q` the
/// `px` just before `w`: (15, 30) against (15, 35).
const SHIFTED_CONSTRUCTION: &str = r#"game Rv151Sc { target: dmg, edition: 1 }
record V { x: u8, y: u8 }
var a: u8 = 7
var v: V = V(x: 1, y: 2)
var q: px = 5
var w: v2 = (10, 20)
scene S {
  v = V(x: a, y: v.x)
  w += (q, w.x)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_a_construction_one_leaf_below_the_destination() {
    must_agree("rv151-sc", SHIFTED_CONSTRUCTION, &ticks(4));
}

/// F1 across two names for one slot: a single actor's `home` (from its
/// base) built from `Hero.a` and `Hero.home.x` (its one slot, by name),
/// `a` the field just before `home`. Before 10ffeff2 the operand test
/// missed these as different operands too (rv148 F1), so this is not a
/// regression, but the same-shape exemption is what still lets it by.
const SHIFTED_SINGLE: &str = r#"game Rv151Ss { target: dmg, edition: 1 }
actor Hero 8x8 {
  a: px = 7
  home: v2 = (1, 2)
  b: px = 3
  far: v2 = (10, 20)
  every frame {
    home = (Hero.a, Hero.home.x)
    far += (Hero.b, Hero.far.x)
  }
}
scene S {
  spawn Hero(pos: (10, 20))
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv151_a_construction_through_a_single_actors_name() {
    must_agree("rv151-ss", SHIFTED_SINGLE, &ticks(4));
}
