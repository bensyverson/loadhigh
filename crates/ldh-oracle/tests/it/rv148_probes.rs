//! Review rv148's probes of 7820d68d (repeat, vector compound assignment,
//! temporaries past eight bytes): small programs built through gbcli and
//! compared with the interpreter tick by tick. Each asserts what the
//! language requires, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// A `repeat` in a `fn` whose body calls a proc as a statement: it never
/// waits, but the lowering reads a call as a wait and refuses it.
const REP_IN_FN: &str = r#"game RepInFn { target: dmg, edition: 1 }
var n: u8 = 0
proc inc() { n +%= 1 }
proc twice(k: u8) {
  repeat k { inc() }
}
scene S {
  every frame { twice(2) }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_repeat_with_a_call_in_a_proc() {
    must_agree("rep-in-fn", REP_IN_FN, &ticks(4));
}

/// `pos += (1, w.pos.x)` in a `for` over the actor's own pool: when `w`
/// is the running slot, the right side's `y` reads the `x` the in-place
/// sum has just written (own field as `Saved`, the item's as `Base`).
const ALIAS_FOR: &str = r#"game AliasFor { target: dmg, edition: 1 }
actor Walker 8x8 {
  every frame {
    for w in walkers {
      pos += (1, w.pos.x)
    }
  }
}
pool walkers: Walker[1]
scene S {
  spawn Walker(pos: (10, 20)) in walkers
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_vector_in_place_aliased_through_a_pool_walk() {
    must_agree("alias-for", ALIAS_FOR, &ticks(4));
}

/// The same aliasing in a plain copy (assign_parts, before 7820d68d):
/// `pos = (w.pos.y, w.pos.x)`, a swap through the pool walk's item.
const SWAP_FOR: &str = r#"game SwapFor { target: dmg, edition: 1 }
actor Walker 8x8 {
  every frame {
    for w in walkers {
      pos = (w.pos.y, w.pos.x)
    }
  }
}
pool walkers: Walker[1]
scene S {
  spawn Walker(pos: (10, 20)) in walkers
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_vector_copy_aliased_through_a_pool_walk() {
    must_agree("swap-for", SWAP_FOR, &ticks(4));
}

/// Every `Dir` member as a unit vector in a compound assignment (the
/// authors' test holds `d` at its default only).
const DIRS: &str = r#"game Dirs { target: dmg, edition: 1 }
var p: v2 = (100, 100)
var d: Dir
var t: u8 = 0
scene S {
  every frame {
    p += d
    p -= d
    p += d
    t +%= 1
    if t % 4 == 0 { d = .up }
    if t % 4 == 1 { d = .down }
    if t % 4 == 2 { d = .left }
    if t % 4 == 3 { d = .right }
  }
}
start S
"#;

#[test]
fn rv148_every_dir_as_a_unit_vector() {
    must_agree("dirs", DIRS, &ticks(10));
}

/// A `repeat` whose body calls a `proc` as a statement, counted where a
/// wait cannot happen: the counter must be right in a scene and in a
/// pooled actor whose two slots run it one after the other.
const REP_CALL: &str = r#"game RepCall { target: dmg, edition: 1 }
var n: u8 = 0
proc inc() { n +%= 1 }
actor A 8x8 {
  k: u8 = 2
  every frame {
    repeat k { inc() }
    k += 1
  }
}
pool as_: A[2]
scene S {
  spawn A() in as_
  spawn A(k: 5) in as_
  every frame {
    repeat 3 { inc() }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_repeat_with_a_call_statement() {
    must_agree("rep-call", REP_CALL, &ticks(6));
}

/// Spilled `let`s live across an `emit` whose handler is the same kind's,
/// with its own spill.
const SPILL_EMIT: &str = r#"game SpillEmit { target: dmg, edition: 1 }
var sum: px = 0
var heard: px = 0
actor W 8x8 {
  every frame {
    let a = pos.x + 1
    let b = pos.y + 2
    let c = a + b
    emit ping
    sum = a + b + c + (pos.x - 3)
    pos.x += 1
  }
  on ping {
    let e = pos.x + 5
    let f = pos.y + 6
    let g = e + f
    heard = e + f + g + (pos.y - 1)
  }
}
pool ws: W[2]
scene S {
  spawn W(pos: (10, 20)) in ws
  spawn W(pos: (30, 40)) in ws
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_spills_across_an_emit_into_the_same_kind() {
    must_agree("spill-emit", SPILL_EMIT, &ticks(6));
}

/// `g += (g.y, g.x)` and `pos -= (pos.y, pos.x)`: the in-place sum's own
/// alias guard (no test of the authors' reaches it; mutation-checked).
const SELF_SWAP: &str = r#"game SelfSwap { target: dmg, edition: 1 }
var g: v2 = (5, 7)
actor A 8x8 {
  every frame { pos -= (pos.y, pos.x) }
}
scene S {
  spawn A(pos: (30, 4))
  every frame { g += (g.y, g.x) }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv148_vector_in_place_reads_its_own_swapped_components() {
    must_agree("self-swap", SELF_SWAP, &ticks(5));
}
