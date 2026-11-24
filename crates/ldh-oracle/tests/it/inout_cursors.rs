//! Review rv167 F1's reach (leaf masXgF; patterns.md Errata 221): an
//! `&` argument read through a cursor keeps its own element while later
//! arguments set that cursor again: an element's field, an element of an
//! array inside an element, a `fn` call among the arguments, and three
//! arguments at once. Built through gbcli and compared with the
//! interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

const SHAPES: &str = r#"game InoutShapes { target: dmg, edition: 1 }
record P { v: u8 = 0, w: u8 = 0 }
record Q { ps: P[3], k: u8 = 0 }
var xs: P[4]
var ys: P[4]
var zs: P[4]
var qs: Q[2]
var rs: Q[2]
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var e: u8 = 0
proc bump(inout l: u8, inout r: u8) {
  l += 1
  r += 3
}
proc three(inout x: P, inout y: P, inout z: P) {
  x.v += 1
  y.w += 2
  z.v +%= 5
}
proc deep(inout x: P, inout y: P) {
  x.w += 1
  y.v += 4
}
fn pick(n: u8) -> u8 {
  return (n + 2) % 4
}
scene S {
  every frame {
    bump(&xs[t % 4].v, &xs[(t + 1) % 4].w)
    three(&xs[t % 4], &ys[pick(t)], &zs[(t + 3) % 4])
    deep(&qs[t % 2].ps[t % 3], &rs[(t + 1) % 2].ps[(t + 1) % 3])
    a = xs[t % 4].v
    b = xs[(t + 1) % 4].w
    c = ys[(t + 2) % 4].w +% zs[(t + 3) % 4].v
    d = qs[t % 2].ps[t % 3].w
    e = rs[(t + 1) % 2].ps[(t + 1) % 3].v
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_inout_arguments_through_the_cursor_keep_their_elements() {
    must_agree("inout-shapes", SHAPES, &ticks(14));
}

/// Compound assignments whose place and value both read below computed
/// indexes (a `fn` call between), a record built from two elements'
/// fields and passed by value, and a whole element copied between two
/// computed indexes of one array in one statement.
const STATEMENTS: &str = r#"game CursorStatements { target: dmg, edition: 1 }
record P { v: u8 = 1, w: u8 = 2 }
record Q { ps: P[3], k: u8 = 0 }
var xs: P[4]
var qs: Q[2]
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
fn pick(n: u8) -> u8 {
  return (n + 2) % 4
}
fn sum(p: P) -> u8 {
  return p.v +% p.w
}
scene S {
  every frame {
    xs[t % 4].v +%= xs[pick(t)].w +% xs[(t + 1) % 4].v
    qs[t % 2].ps[t % 3].w +%= qs[(t + 1) % 2].ps[(t + 2) % 3].v
    a = sum(P(v: xs[t % 4].v, w: xs[(t + 3) % 4].w))
    xs[(t + 1) % 4] = xs[pick(t + 1)]
    b = xs[(t + 1) % 4].w
    c = qs[t % 2].ps[t % 3].w
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn statements_reading_several_computed_indexes_agree() {
    must_agree("inout-statements", STATEMENTS, &ticks(14));
}
