//! Leaf 7IKhyR: what fixtures/parse/s4/raster.ldh needs of both executors, each
//! built through gbcli and compared with the interpreter tick by tick.
//! `sin` and `cos` at run time (04 ▸ 6; the ROM reads one 256-entry table
//! of ldh-tables' `SIN`), a top-level `let` table whose rule calls a `fn`
//! that uses `sin` (the lowering folds the call at compile time), and
//! `for (i, a) in pool`, whose `i` counts the slots.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// `sin` and `cos` of a run-time angle, an angle that wraps, and a `fn`
/// that floors a scaled `sin` as std.bands' `wave_at` does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_sin_and_cos_of_a_run_time_angle_agree() {
    must_agree(
        "sin-run",
        r"game SinRun { target: dmg, edition: 1 }
var angle: u8 = 0
var s: fx = 0
var c: fx = 0
var w: i8 = 0
var acc: fx = 0
fn wave(i: u16, amp: i8) -> i8 {
  return floor((amp as fx) * sin((i << 3) as! u8)) as i8
}
scene S {
  every frame {
    s = sin(angle)
    c = cos(angle)
    w = wave(angle as u16, 3)
    acc += s
    angle +%= 7
  }
}
start S
",
        &ticks(80),
    );
}

/// A top-level `let` table built by an array rule over `fn` calls, the
/// shape of raster.ldh's WAVE and ROAD_LEFT, read at a computed index.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_let_table_of_fn_calls_with_sin_is_folded_and_agrees() {
    must_agree(
        "sin-let",
        r"game SinLet { target: dmg, edition: 1 }
fn wave_at(i: u16, amp: i8) -> i8 { return floor((amp as fx) * sin((i << 3) as! u8)) as i8 }
fn bow_at(i: u16, k: i8) -> i8 {
  let far = 143 - (i as i32)
  return ((k as i32) * far * far / 256) as! i8
}
let WAVE: i8[32] = [for i in 0..32: wave_at(i, 2)]
let BOW: i8[144] = [for i in 0..144: bow_at(i, -2)]
var t: u8 = 0
var a: i8 = 0
var b: i8 = 0
scene S {
  every frame {
    a = WAVE[(t +% 5) & 31]
    b = BOW[t % 144]
    t +%= 3
  }
}
start S
",
        &ticks(60),
    );
}

/// `for (i, a) in pool` in a handler: `i` is the slot's number, so a
/// killed slot leaves a gap, and `break` and `continue` leave or pass the
/// walk as in a plain one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pair_walk_over_a_pool_binds_the_slot_and_agrees() {
    must_agree(
        "pair-pool",
        r"game PairPool { target: dmg, edition: 1 }
actor M 8x8 {
  v: u8 = 0
}
pool ms: M[4]
var order: u16 = 0
var sum: u16 = 0
var last: u8 = 0
var picked: u8 = 0
var t: u8 = 0
scene S {
  every frame {
    t += 1
    order = 0
    for (i, m) in ms {
      order = order * 10 + (i as u16)
      sum += (m.v as u16) + (i as u16) * 100
      last = i
      if i == t % 4 { picked = m.v }
      if t == 5 && i == 1 { kill m }
    }
    for (i, m) in ms {
      if i == 0 { continue }
      if m.v == 30 { break }
      last = i + 50
    }
  }
  spawn M(v: 10) in ms
  spawn M(v: 20) in ms
  spawn M(v: 30) in ms
  spawn M(v: 40) in ms
  wait 100
}
start S
",
        &ticks(20),
    );
}

/// The same pair in a `proc` over a pool parameter (a walk per admitted
/// group), the form `show_rival` takes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pair_walk_over_a_pool_parameter_in_a_proc_agrees() {
    must_agree(
        "pair-param",
        r"game PairParam { target: dmg, edition: 1 }
actor M 8x8 {
  v: u8 = 0
}
pool ms: M[3]
var picked: u8 = 0
var tot: u8 = 0
var t: u8 = 0
proc pick(xs: pool M, who: u8) {
  for (i, m) in xs {
    tot += i
    if i == who { picked = m.v }
  }
}
scene S {
  every frame {
    t += 1
    pick(ms, t % 3)
  }
  spawn M(v: 7) in ms
  spawn M(v: 8) in ms
  spawn M(v: 9) in ms
  wait 100
}
start S
",
        &ticks(20),
    );
}

/// `sin` in a start value and in a constant array's elements, where the
/// lowering cannot fold the call to a number: the program builds and
/// agrees, the values computed when the ROM starts.
#[test]
fn sin_in_start_values_and_constant_arrays_agrees() {
    must_agree(
        "sin-start",
        r"game SinStart { target: dmg, edition: 1 }
let SINS: fx[4] = [sin(0), sin(64), sin(128), sin(192)]
var base: fx = sin(32)
var half: fx = cos(32) / 2
var k: u8 = 0
var got: fx = 0
scene S {
  every frame {
    got = SINS[k % 4] + base + half
    k += 1
  }
}
start S
",
        &ticks(12),
    );
}

/// A pair walk whose body waits keeps its slot number across the wait, which
/// the parked walk does not: refused by name, not built wrong. The plain
/// walk of the same body still builds and agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pair_walk_whose_body_waits_is_refused_and_the_plain_walk_agrees() {
    let body = |head: &str| {
        format!(
            r"game PairWait {{ target: dmg, edition: 1 }}
actor M 8x8 {{
  v: u8 = 0
}}
pool ms: M[2]
var n: u8 = 0
scene S {{
  spawn M(v: 1) in ms
  spawn M(v: 2) in ms
  wait 1
  {head} {{
    n += 1
    wait 2
    n += 10
  }}
  wait 100
}}
start S
"
        )
    };
    agrees_or_is_refused(
        "pair-wait",
        &body("for (i, m) in ms"),
        &ticks(20),
        "over a pool whose body waits",
    );
    must_agree("plain-wait", &body("for m in ms"), &ticks(20));
}
