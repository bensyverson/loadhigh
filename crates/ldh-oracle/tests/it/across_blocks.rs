//! Leaves 0NnAAF and xIvSHR: values read in place across blocks (ldh-opt
//! across.rs), as std.platformer's `pad()` and `Hit` are: a record a
//! routine returns read from its `ret`, the buttons tested where they were
//! copied into bools, and private copies read from their source, beside
//! the writes that must stop them. Built through gbcli and compared with
//! the interpreter, with the LIR checked to have taken the rewrite, so the
//! agreement is about it.

use ldh_ir::lir::{Cond, Op, Operand, Program};

use crate::results_in_place::lowered;
use crate::rv114_probes::must_agree;

/// `drive` builds a `Controls` from the pad and reads it past branches;
/// `scan` builds a `Hit` across a loop, and the actor reads its fields
/// past branches and a call; `shift` copies a local, then writes the one
/// it copied on one path; `walk` reads a copy round a loop that writes its
/// source after the read.
const ACROSS: &str = r"game Across { target: dmg, edition: 1 }
record Controls { dir: i8 = 0, jump: bool = false, short: bool = false }
record Hit { ground: bool = false, hazard: bool = false, picked: bool = false, at: u8 = 0 }
var pad: u8 = 0
var speed: i16 = 0
var jumps: u8 = 0
var shorts: u8 = 0
var ducks: u8 = 0
var hazards: u8 = 0
var picks: u8 = 0
var grounds: u8 = 0
var last: u16 = 0
var shifted: u8 = 0
var walked: u16 = 0
var count: u8 = 0

fn intent() -> Controls {
  return Controls(dir: (held.right as i8) - (held.left as i8), jump: pressed.a, short: released.a)
}
proc drive(inout v: i16) {
  let p = intent()
  if p.dir > 0 { v += 2 } else if p.dir < 0 { v -= 2 } else if v > 0 { v -= 1 }
  if p.jump { jumps +%= 1 }
  if !p.jump && p.short { shorts +%= 1 }
  if held.down && p.jump { ducks +%= 1 }
  if p.short { v = 0 }
}
proc scan(row: u8) -> Hit {
// PAD
  var h = Hit()
  var c: u8 = 0
  while c < 4 max 4 {
    if (row +% c) % 3 == 0 { h.hazard = true }
    if (row +% c) % 5 == 0 && !h.picked {
      h.picked = true
      h.at = c +% row
    }
    c += 1
  }
  h.ground = row % 2 == 0
  return h
}
proc note(k: u8) {
// PAD
  count +%= k
}
proc shift(k: u8) -> u8 {
// PAD
  var x = k
  x +%= 1
  let y = x
  if k % 3 == 0 { x +%= 7 }
  var z: u8 = 0
  if k % 2 == 0 { z = y } else { z = y +% x }
  return z
}
proc walk(k: u8) -> u16 {
// PAD
  var x: u16 = k as u16
  x += 1
  let first = x
  var total: u16 = 0
  var i: u8 = 0
  while i < 4 max 4 {
    total +%= first
    x +%= 3
    i += 1
  }
  return total +% x
}
actor A 8x8 {
  v: i16 = 0
  k: u8 = 0
  every frame {
    drive(&v)
    speed = v
    k +%= 1
    let hit = scan(k)
    if hit.hazard { hazards +%= 1 }
    if hit.picked {
      picks +%= 1
      note(k)
      last = (hit.at as u16) + 1
    }
    if hit.ground { grounds +%= 1 }
    shifted = shift(k)
    walked = walk(k)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

/// Pads a routine past the inliner's `INLINE_OPS`.
const PAD: &str = "  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n";

fn source() -> String {
    ACROSS.replace("// PAD\n", PAD)
}

/// Right, left, both ends of A's press, Down held with it, over 60 ticks.
fn input() -> String {
    let mut keys = Vec::new();
    for t in (2..56).step_by(6) {
        keys.push(format!(r#"[{t}, ["right", "a"]]"#));
        keys.push(format!(r#"[{}, ["right"]]"#, t + 1));
        keys.push(format!(r#"[{}, ["left", "down", "a"]]"#, t + 3));
        keys.push(format!(r#"[{}, []]"#, t + 5));
    }
    format!(
        r#"{{"ticks": 60, "keys": [{}], "pokes": []}}"#,
        keys.join(", ")
    )
}

/// The bools `p` sets from a press or a release.
fn edge_bools(p: &Program) -> usize {
    (p.routines.iter().flat_map(|r| &r.blocks))
        .chain(p.scripts.iter().flat_map(|s| &s.blocks))
        .flat_map(|b| &b.ops)
        .filter(|op| {
            matches!(
                op,
                Op::Set { cond: Cond::Button { set, .. }, .. }
                    if *set != ldh_ir::ast::ButtonSet::Held
            )
        })
        .count()
}

/// The copies of `scan`'s result into temporaries.
fn hit_copies(p: &Program) -> usize {
    let frame = p
        .routines
        .iter()
        .find(|r| r.name == "scan")
        .and_then(|r| r.frame)
        .expect("scan stays a routine");
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter(|op| {
            matches!(op, Op::Copy { dst: Operand::Tmp { .. }, src: Operand::Abs { address, .. } }
                if *address >= frame.address && *address < frame.address + frame.bytes)
        })
        .count()
}

#[test]
fn values_read_in_place_across_blocks_agree_with_the_interpreter() {
    let before = lowered("across", &source());
    let after = crate::built_roms::optimized(before.clone());
    assert!(edge_bools(&before) > 0);
    assert_eq!(edge_bools(&after), 0, "a press or release is still stored");
    // `hazard` and `picked` are read before the call of `note`, `at` and
    // `ground` after it: those two copies stay.
    assert_eq!((hit_copies(&before), hit_copies(&after)), (4, 2));
    must_agree("across", &source(), &input());
}

/// A spawn into a full `recycle` pool runs the replaced member's `finally`
/// body, which calls `f`: `f`'s result, read before the spawn, is not read
/// from `f`'s frame after it (review rvacross).
const REPLACED: &str = r"game Replaced { target: dmg, edition: 1 }
var pad: u8 = 0
var seen: u8 = 0
var gone: u8 = 0
var n: u8 = 0
var t: u8 = 0
var got: u8 = 0
proc f(k: u8) -> u8 {
// PAD
  return k +% 1
}
actor K 8x8 {
  id: u8 = 0
  race {
    wait 99
  } with {
    wait 98
  } finally {
    gone = f(200)
  }
  loop { yield }
}
pool ks: K[1] recycle
scene S {
  spawn K(id: 1) in ks
  every frame {
    t +%= 1
    if t % 4 == 0 {
      n +%= 1
      let r = f(n)
      spawn K(id: r) in ks
      seen = r
      for k in ks { got = k.id }
    }
  }
}
start S
";

#[test]
fn a_result_read_past_a_replacing_spawns_finally_agrees_with_the_interpreter() {
    must_agree(
        "across-replaced",
        &REPLACED.replace("// PAD\n", PAD),
        r#"{"ticks": 20, "keys": [], "pokes": []}"#,
    );
}

/// The block-local half of the same hole: live.rs's coalescing computes
/// `h`'s argument into `h`'s frame before the replacing spawn, whose
/// `finally` calls `h`.
const REPLACED_ARGUMENT: &str = r"game ReplacedArgument { target: dmg, edition: 1 }
var pad: u8 = 0
var seen: u8 = 0
var gone: u8 = 0
var n: u8 = 0
var t: u8 = 0
proc h(k: u8) -> u8 {
// PAD
  return k
}
actor K 8x8 {
  race {
    wait 99
  } with {
    wait 98
  } finally {
    gone = h(200)
  }
  loop { yield }
}
pool ks: K[1] recycle
scene S {
  spawn K() in ks
  every frame {
    t +%= 1
    if t % 4 == 0 {
      n +%= 1
      let v = n +% 3
      spawn K() in ks
      seen = h(v)
    }
  }
}
start S
";

#[test]
#[ignore = "red probe: live.rs coalesce moves a store past Op::Recycle (found by review rvacross)"]
fn a_value_computed_before_a_replacing_spawn_survives_its_finally() {
    must_agree(
        "across-replaced-argument",
        &REPLACED_ARGUMENT.replace("// PAD\n", PAD),
        r#"{"ticks": 20, "keys": [], "pokes": []}"#,
    );
}
