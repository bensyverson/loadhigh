//! Values: field defaults, references to freed slots, generations, and the
//! number rules of 04 ▸ 6.

use ldh_interp::{DebugCheck, RunError};

use super::{outcome, records, refused, var};

/// A kind's field default that names another of its fields reads the new
/// actor's field, never the spawner's field of the same name: F's `b` is
/// `a + 1` = 4, though the spawning scene has an `a` of 9.
#[test]
fn a_field_default_reads_its_own_actors_field() {
    let src = "var out: u8 = 0
actor F 8x8 {
  a: u8 = 3
  b: u8 = a + 1
  out = b
}
scene S {
  a: u8 = 9
  spawn F
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 3, &[]), "out")[2], 4);
}

/// `self` in a field default is the new actor, never the actor spawning
/// it: G spawns F, and F's `me` must equal F's own `self`.
#[test]
fn self_in_a_field_default_is_the_new_actor() {
    let src = "var ok: u8 = 0
actor F 8x8 {
  me: F? = self
  if me == self { ok = 1 }
}
actor G 8x8 {
  spawn F
}
scene S {
  spawn G
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 4, &[]), "ok")[3], 1);
}

/// A scene's field default reads the scene's fields above it.
#[test]
fn a_scene_field_default_reads_an_earlier_field() {
    let src = "var out: u8 = 0
scene S {
  a: u8 = 3
  b: u8 = a + 1
  out = b
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "out"), [4]);
}

/// A reference to a freed slot is `none` on either side of `==`, and two
/// references to the same freed slot are equal.
#[test]
fn a_freed_reference_equals_none_on_either_side() {
    let src = "var y: u8 = 0
var z: u8 = 0
actor F 8x8 {
  kill
}
scene S {
  prev: F? = none
  other: F? = none
  prev = spawn F
  other = prev
  wait 3
  if none == prev { y = 1 }
  if other == prev { z = 1 }
  loop { yield }
}
start S
";
    let r = records(src, 5, &[]);
    assert_eq!((var(&r, "y")[4], var(&r, "z")[4]), (1, 1));
}

/// 03 ▸ Optional references: a reference to a killed slot reads as `none`.
/// F kills itself on its first turn (tick 1), so in tick 3 `prev == none`
/// holds and `let … else` takes its `else`.
#[test]
fn a_reference_to_a_freed_slot_reads_as_none() {
    let src = "var y: u8 = 0
var z: u8 = 0
var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  kill
}
scene S {
  prev: F? = none
  prev = spawn F
  wait 3
  if prev == none { y = 1 }
  if prev != none { z = 1 }
  let s = prev else {
    e = 9
    loop { yield }
  }
  e = s.hp
  loop { yield }
}
start S
";
    let r = records(src, 5, &[]);
    assert_eq!(var(&r, "y")[4], 1);
    assert_eq!(var(&r, "z")[4], 0);
    assert_eq!(var(&r, "e")[4], 9);
}

/// 03 ▸ Actor references: the generation is 8 bits and wraps after 256
/// reuses of a slot, and "the interpreter's debug check reports a wrapped
/// generation". `prev` holds generation 0; the 256th respawn of F's slot is
/// generation 0 again, and reading through `prev` then must not reach the
/// new actor silently.
#[test]
fn a_wrapped_generation_is_reported() {
    let src = "var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  kill
}
scene S {
  prev: F? = none
  prev = spawn F
  repeat 256 {
    wait 2
    spawn F
  }
  let s = prev else {
    e = 9
    loop { yield }
  }
  e = s.hp
  loop { yield }
}
start S
";
    match outcome(src, 515, &[]) {
        Err(RunError::Debug {
            check: DebugCheck::WrappedGeneration,
            ..
        }) => {}
        other => panic!("expected a wrapped generation, got {other:?}"),
    }
}

/// 255 reuses do not wrap: the stale reference reads as `none` and no
/// check fires.
#[test]
fn a_generation_short_of_wrapping_reads_as_none() {
    let src = "var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  kill
}
scene S {
  prev: F? = none
  prev = spawn F
  repeat 255 {
    wait 2
    spawn F
  }
  let s = prev else {
    e = 9
    loop { yield }
  }
  e = s.hp
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 513, &[]), "e")[512], 9);
}

/// `for i in (a as u16)..b` with a `u8` `a` and a `u16` `b` visits 254 to 257,
/// and `last = i` stores 257; stepping in `a`'s type would wrap 256 to 0. The
/// bounds are written in one type since the hard line (`a..b` is D-MIXED-TYPES,
/// rulings ▸ Fifty-second round 4 (2)).
#[test]
fn a_range_with_a_widened_bound_steps_in_the_wider_type() {
    let src = "var a: u8 = 254
var b: u16 = 258
var last: u16 = 0
scene S {
  for i in (a as u16)..b {
    last = i
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "last"), [257]);
}

/// 04 ▸ 6 gives `v2 / scalar`, not `scalar / v2`: `64 / p` (D-TYPE-MISMATCH
/// since leaf 1RMWGH) must not compute `p / 64`, as it did. The reviewer's probe asserted `(64 / 4, 64 / 8)`; with no rule to
/// compute, the interpreter refuses it by name.
#[test]
fn a_scalar_over_a_v2_is_refused_not_swapped() {
    let src = "var p: v2 = (4, 8)
var q: v2 = (0, 0)
scene S {
  q = 64 / p
  loop { yield }
}
start S
";
    match refused(src, 1, &[], "D-TYPE-MISMATCH") {
        Err(RunError::Unsupported(u)) => assert!(u.what.contains("scalar before a vector")),
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// A scalar times a `v2` scales each component, in its written order.
#[test]
fn a_scalar_times_a_v2_scales_it() {
    let src = "var p: v2 = (4, 8)
var q: v2 = (0, 0)
scene S {
  q = 3 * p
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((r[0].vars["q.x"], r[0].vars["q.y"]), (12 << 8, 24 << 8));
}

/// 04 ▸ 6: an integer literal takes its context's type; 256 does not fit
/// the `u8` beside it, and `w < 256` is true for every `u8` (D-LITERAL-RANGE
/// since leaf 1RMWGH). Wrapping the literal to 0 makes it false.
#[test]
fn a_comparison_with_a_literal_past_the_type_is_exact() {
    let src = "var w: u8 = 7
var lt: bool = false
scene S {
  lt = w < 256
  loop { yield }
}
start S
";
    let r = refused(src, 1, &[], "D-LITERAL-RANGE").expect("the run");
    assert_eq!(var(&r, "lt"), [1]);
}

/// 04 ▸ 6: `as` is checked in the interpreter unless `as!`; -1 does not
/// fit a `u8` (D-LITERAL-RANGE since leaf 1RMWGH). A literal operand was
/// converted unchecked.
#[test]
fn a_checked_as_of_a_negative_literal_fires() {
    let src = "var c: u8 = 0
scene S {
  c = (0 - 1) as u8
  loop { yield }
}
start S
";
    match refused(src, 1, &[], "D-LITERAL-RANGE") {
        Err(RunError::Debug { tick: 0, .. }) => {}
        other => panic!("expected a debug check, got {other:?}"),
    }
}

/// 04 ▸ 6: `floor`, `ceil` and `round` take `fx`/`px`; a fixed-point
/// literal argument is an `fx` (`ldh check` accepts it), so the call runs.
#[test]
fn rounding_a_literal_runs() {
    let src = "var x: fx = 0.0
var s: i8 = 0
scene S {
  x = floor(1.5)
  s = sign(0.5)
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "x"), var(&r, "s")), (vec![256], vec![1]));
}

/// `if let` is on the list the interpreter refuses; it must either refuse
/// it or run it right, never half-run it.
#[test]
fn an_if_let_is_refused_or_run_right() {
    let src = "var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
}
scene S {
  prev: F? = none
  prev = spawn F
  if let f = prev {
    e = f.hp
  }
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(RunError::Unsupported(_)) => {}
        Ok(r) => assert_eq!(var(&r, "e"), [1]),
        Err(e) => panic!("{e:?}"),
    }
}
