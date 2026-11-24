//! Leaf s0NPO7: `break` and `continue` in a `for` body on the ROM (04 §5),
//! which the scroller's `control` needs (`if landed { break }` in its walk
//! of the lifts). `break` leaves the whole walk, every group of a
//! protocol's included, restoring F1's saved base; `continue` goes on to
//! the next slot. Built through gbcli and compared with the interpreter
//! tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A pool walk in a scene's handler, in a proc (a routine or inlined) and
/// in a `fn` returning after the loop: `break` at a slot chosen by the
/// tick, `continue` past odd slots, and a `break` in a `repeat` inside the
/// body, which leaves only the `repeat`.
const POOL: &str = r#"game ForBreak { target: dmg, edition: 1 }
var seen: u8 = 0
var odd: u8 = 0
var inner: u8 = 0
var t: u8 = 0
var p: u8 = 0
var f: u8 = 0
actor B 8x8 {
  k: u8 = 0
}
pool bs: B[4]
proc walk_in_proc() {
  for b in bs {
    p += 1
    if b.k == 2 { break }
  }
}
fn count_to(n: u8) -> u8 {
  var c: u8 = 0
  for b in bs {
    if b.k >= n { break }
    c += 1
  }
  return c
}
scene S {
  every frame {
    t += 1
    for b in bs {
      seen += 1
      if b.k == t % 5 { break }
    }
    for b in bs {
      if b.k % 2 == 0 { continue }
      odd += b.k
    }
    for b in bs {
      var i: u8 = 0
      repeat 9 {
        i += 1
        if i == b.k + 1 { break }
      }
      inner += i
    }
    walk_in_proc()
    f += count_to(t % 4)
  }
  spawn B(k: 0) in bs
  spawn B(k: 1) in bs
  spawn B(k: 2) in bs
  spawn B(k: 3) in bs
  loop { yield }
}
start S
"#;

#[test]
fn break_and_continue_in_a_pool_walk_agree_with_the_interpreter() {
    must_agree("forbrk-pool", POOL, &ticks(12));
}

/// A protocol's walk lowers its body once per conforming group; `break` in
/// the first group's copy must skip the second group too, and `continue`
/// must go on within the group it is in.
const PROTOCOL: &str = r#"game ForBreakProto { target: dmg, edition: 1 }
protocol Tag { v: u8 }
var hit: u8 = 0
var sum: u8 = 0
var t: u8 = 0
actor A: Tag 8x8 {
  v: u8 = 0
}
actor C: Tag 8x8 {
  v: u8 = 0
}
pool as_: A[2]
pool cs: C[2]
scene S {
  every frame {
    t += 1
    for x in Tag {
      hit += 1
      if x.v == t % 6 { break }
    }
    for x in Tag {
      if x.v == 1 || x.v == 4 { continue }
      sum += x.v
    }
  }
  spawn A(v: 1) in as_
  spawn A(v: 2) in as_
  spawn C(v: 3) in cs
  spawn C(v: 4) in cs
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_break_and_continue_in_a_protocol_walk_agree_with_the_interpreter() {
    must_agree("forbrk-proto", PROTOCOL, &ticks(12));
}
