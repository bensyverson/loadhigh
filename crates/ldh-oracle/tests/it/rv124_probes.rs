//! Review rv124's probes of commit 8eddf58a (records, vectors, and calls
//! through K1's static frames): small programs lowered, emitted, built
//! through gbcli and compared with the interpreter, as rv114_probes.rs
//! does. Each probe asserts what the language requires, so a red probe is
//! a finding. Leaf XxhJ8c made the nine red ones pass; they stay as
//! regressions.

use crate::rv114_probes::{must_agree, ticks};

/// A `fn`'s record value read by field (`mk(a).x`) is the callee's `ret`
/// slot itself, not a copy, so a second call of the same `fn` in the same
/// expression overwrites it before the sum reads it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_field_of_a_call_survives_a_second_call() {
    must_agree(
        "fieldcall",
        r"game FieldCall { target: dmg, edition: 1 }
var a: px = 1
var r: px = 0
fn mk(n: px) -> v2 { return (n, n + n) }
actor A 8x8 {
  every frame {
    a += 1
    r = mk(a).x + mk(3).x
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// Two record arguments that are both values of one `fn` pass the same
/// address (that `fn`'s `ret` slot), so the callee sees the second value
/// twice.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_two_record_arguments_from_one_fn() {
    must_agree(
        "twoargs",
        r"game TwoArgs { target: dmg, edition: 1 }
var a: px = 1
var r: px = 0
fn mk(n: px) -> v2 { return (n, n) }
fn sum(p: v2, q: v2) -> px { return p.x + q.y }
actor A 8x8 {
  every frame {
    a += 1
    r = sum(mk(a), mk(5))
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// A record argument that is a `fn`'s value points into that `fn`'s frame;
/// the callee calling the same `fn` again overwrites its own argument.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_record_argument_from_a_fn_the_callee_calls() {
    must_agree(
        "argret",
        r"game ArgRet { target: dmg, edition: 1 }
var a: px = 1
var r: px = 0
fn mk(n: px) -> v2 { return (n, n) }
fn use_it(p: v2) -> px {
  let q = mk(9)
  return p.x + q.x
}
actor A 8x8 {
  every frame {
    a += 1
    r = use_it(mk(a))
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// A vector built from a slot and a computed leaf passes by the first
/// leaf's address alone (calls.rs ▸ addressable looks at the first leaf
/// only), so the callee reads the slot's neighbor for `.y`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_mixed_construction_passed_by_address() {
    must_agree(
        "mixedctor",
        r"game MixedCtor { target: dmg, edition: 1 }
var gx: px = 3
var gy: px = 40
var r: px = 0
fn sumv(p: v2) -> px { return p.x + p.y }
actor A 8x8 {
  every frame {
    gx += 1
    r = sumv((gx, gx + 1))
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// Two slots out of order: `(gy, gx)` passes `gy`'s address, so the
/// callee reads `gy` and whatever follows it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_reordered_slots_passed_by_address() {
    must_agree(
        "reorder",
        r"game Reorder { target: dmg, edition: 1 }
var gx: px = 3
var gy: px = 40
var r: px = 0
fn diff(p: v2) -> px { return p.x - p.y }
actor A 8x8 {
  every frame {
    gx += 1
    r = diff((gy, gx))
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// `f(f(1))`, a call inside a call's argument, and a sum live across a
/// call: sound by construction; kept as a guard.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_nested_calls_and_live_temps() {
    must_agree(
        "nested",
        r"game Nested { target: dmg, edition: 1 }
var a: u8 = 1
var r: u8 = 0
var s: u16 = 0
fn dbl(x: u8) -> u8 { return x + x }
fn add3(x: u16, y: u16, z: u16) -> u16 { return x + y + z }
actor A 8x8 {
  every frame {
    a += 1
    r = dbl(dbl(a)) + (a + 3) + dbl(1)
    s = add3((a as u16) + 700, dbl(a) as u16, add3(1, 2, a as u16))
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(5),
    );
}

/// Shifts: counts at the width's last bit (the checker refuses a count of
/// the width or more, D-LITERAL-RANGE), signed and multi-byte values, and
/// a `u8` shift cast wider. A guard; green.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_shift_rows() {
    must_agree(
        "shifts",
        r"game Shifts { target: dmg, edition: 1 }
var b: u8 = 0x31
var s8: i8 = -100
var s16: i16 = -3000
var w: u16 = 0
var o1: u8 = 0
var o2: i8 = 0
var o3: i16 = 0
var o4: u16 = 0
var o5: i16 = 0
actor A 8x8 {
  every frame {
    b += 3
    s8 += 1
    s16 -= 77
    o1 = b << 7
    o2 = s8 >> 7
    o3 = s16 >> 5
    o4 = (b as u16) << 9
    o5 = s16 << 3
    w = (b << 4) as u16
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(5),
    );
}

/// floor and ceil of negative and positive fixed-point values.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_floor_ceil_negative() {
    must_agree(
        "floorceil",
        r"game FloorCeil { target: dmg, edition: 1 }
var v: fx = -2
var f1: fx = 0
var c1: fx = 0
var p: px = -3
var f2: px = 0
var c2: px = 0
actor A 8x8 {
  every frame {
    v += 0.375
    p += 0.75
    f1 = floor(v)
    c1 = ceil(v)
    f2 = floor(p)
    c2 = ceil(p)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(12),
    );
}

/// A callee that walks a pool must keep the caller's base (`DE`), which
/// the caller's own field writes after the call go through. A guard;
/// green.
#[test]
fn rv124_callee_for_loop_keeps_caller_base() {
    must_agree(
        "calleefor",
        r"game CalleeFor { target: dmg, edition: 1 }
var n: u8 = 0
pool bs: B[2]
proc count_bs(k: u8) {
  for b in bs {
    b.hits += k
    n += 1
  }
}
actor B 8x8 {
  hits: u8 = 0
  every frame { yield }
}
actor A 8x8 {
  mine: u8 = 0
  every frame {
    mine += 1
    count_bs(2)
    mine += 1
  }
}
scene Main {
  spawn B() in bs
  spawn B() in bs
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// A single kind passed to an actor parameter from a scene: its address
/// operand is an `Operand::Single` the union never resolves (values.rs ▸
/// operands_mut does not visit `Op::Addr`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_single_kind_passed_by_address() {
    must_agree(
        "singleaddr",
        r"game SingleAddr { target: dmg, edition: 1 }
proc mark(a: A) {
  a.flip = !a.flip
}
actor A 8x8 {
  every frame { yield }
}
scene Main {
  spawn A()
  loop {
    mark(A)
    yield
  }
}
start Main
",
        &ticks(4),
    );
}

/// An `inout` and a record parameter passed on from one routine to
/// another (`Op::Addr` of an `Operand::Ind`), a shift through a pointer,
/// and a pool item's record field by address through the saved base.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_pointers_passed_on() {
    must_agree(
        "passon",
        r"game PassOn { target: dmg, edition: 1 }
var r: px = 0
var q: i16 = 0
pool bs: B[2]
proc inner(inout v: v2, k: v2) {
  v.x += k.y
}
proc outer(inout v: v2, k: v2, inout n: i16) {
  inner(&v, k)
  n = n >> 2
}
fn ysum(k: v2) -> px { return k.x + k.y }
actor B 8x8 {
  at: v2 = (2, 3)
  every frame { yield }
}
actor A 8x8 {
  w: v2 = (1, 1)
  every frame {
    q -= 300
    outer(&w, (2, 5), &q)
    r = w.x
    for b in bs {
      r += ysum(b.at)
    }
  }
}
scene Main {
  spawn B() in bs
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(5),
    );
}

/// A `let` of a record in a trail passed to a record parameter: its leaves
/// are temporaries, which calls.rs ▸ addressable refuses.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_let_record_passed_to_a_record_parameter() {
    must_agree(
        "letrec",
        r"game LetRec { target: dmg, edition: 1 }
var gp: v2 = (1, 2)
var r: px = 0
fn sumv(p: v2) -> px { return p.x + p.y }
actor A 8x8 {
  every frame {
    let v = gp
    gp.x += 1
    r = sumv(v)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// A whole-value assignment whose source leaves are its destination's in
/// another order (parts.rs ▸ assign_parts' temporary): a swap of a `var`,
/// of an actor's field, and through an `inout`. A guard; green, and red
/// with assign_parts' overlap test removed (no committed test was).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_overlapping_whole_value_assignment() {
    must_agree(
        "swaps",
        r"game Swaps { target: dmg, edition: 1 }
var gp: v2 = (1, 2)
var gv: vel2 = (0.5, -1)
proc rot(inout v: v2) { v = (v.y, v.x) }
actor A 8x8 {
  w: v2 = (3, 9)
  every frame {
    gp.x += 1
    gp = (gp.y, gp.x)
    w = (w.y, w.x)
    gv = (gv.y, gv.x)
    rot(&w)
    rot(&gp)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(5),
    );
}

/// An actor's `pos` passed to a `v2` parameter by address: the base keeps
/// `pos.y` three bytes after `pos.x` (statics.rs ▸ root_leaves) and a `v2`
/// parameter reads `.y` at its own leaves' offset, which agree only while
/// `px` is three bytes. The committed tests read only `pos.x` through a
/// parameter. A guard; green.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_pos_y_through_a_v2_parameter() {
    must_agree(
        "posy",
        r"game PosY { target: dmg, edition: 1 }
var r: px = 0
fn gety(p: v2) -> px { return p.y }
proc lift(inout p: v2) { p.y += 1 }
actor A 8x8 {
  every frame {
    pos.y += 2
    r = gety(pos)
    lift(&pos)
  }
}
scene Main {
  spawn A(pos: (10, 20))
  loop { yield }
}
start Main
",
        &ticks(4),
    );
}

/// `return` from inside a `for` over a pool in a routine: F1's loop keeps
/// the owner's base pushed on the stack (code.rs ▸ saved_hl), so the
/// routine's `ret` must leave the loop's stack first.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_return_from_inside_a_pool_loop() {
    must_agree(
        "retfor",
        r"game RetFor { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
pool bs: B[3]
fn first_big(min: u8) -> u8 {
  for b in bs {
    if b.hits >= min { return b.hits }
  }
  return 0
}
proc bump_first(min: u8) {
  for b in bs {
    if b.hits >= min {
      b.hits += 1
      return
    }
  }
}
actor B 8x8 {
  hits: u8 = 0
  every frame { hits += 1 }
}
actor A 8x8 {
  mine: u8 = 0
  every frame {
    mine += 1
    n = first_big(2)
    bump_first(3)
    m = mine
  }
}
scene Main {
  spawn B() in bs
  spawn B() in bs
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(6),
    );
}

/// A `proc` with no parameters, locals or value is inlined (frames.rs ▸
/// inlined), also inside a routine; its own `return` then lowers through
/// calls.rs ▸ return_stmt as the enclosing routine's `return`, skipping
/// the rest of the caller.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv124_inlined_proc_return_inside_a_routine() {
    must_agree(
        "inlret",
        r"game InlRet { target: dmg, edition: 1 }
var g: u8 = 0
var h: u8 = 0
var k: u8 = 0
proc early() {
  if g > 2 { return }
  k += 1
}
proc outer(x: u8) {
  early()
  h += x
}
actor A 8x8 {
  every frame {
    g += 1
    outer(2)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
",
        &ticks(6),
    );
}
