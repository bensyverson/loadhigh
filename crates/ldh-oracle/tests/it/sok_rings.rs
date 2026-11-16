//! Leaf nKrsTG, Sokoban's undo history: a scene field `ring<T, N>` of
//! records (03 ▸ Types; ldh-interp ring.rs): `push` on top, dropping the
//! oldest on a full ring (question 600), `pop` taking the top off as an
//! optional read by `let … else` in a `proc`, and the ring empty again at
//! the scene's next start. Built through gbcli and compared with the
//! interpreter.

use crate::rv114_probes::{must_agree, ticks};

const RINGS: &str = r#"game Rings { target: dmg, edition: 1 }
record Mv { x: i8, y: i8, d: u8, b: bool }
var popped: u8 = 0
var empty: u8 = 0
var lastx: i8 = 0
var lasty: i8 = 0
var lastd: u8 = 0
var lastb: bool = false
proc take() {
  let m = S.h.pop() else {
    empty += 1
    return
  }
  popped += 1
  lastx = m.x
  lasty = m.y
  lastb = m.b
  lastd = m.d
}
scene S {
  h: ring<Mv, 4>
  n: u8 = 0
  loop {
    n += 1
    if n < 7 {
      h.push(Mv(x: n as i8, y: 0 - (n as i8), d: n + 30, b: n > 3))
    } else {
      take()
    }
    if n == 9 { h.push(Mv(x: 50, y: 51, d: 52, b: true)) }
    if n == 14 { goto S }
    yield
  }
}
start S
"#;

/// Six pushes into a ring of four (the two oldest dropped), then a pop a
/// tick through a `proc`'s `let … else` past empty, a push between, then
/// a fresh scene start, twice over.
#[test]
fn a_ring_scene_field_agrees_with_the_interpreter() {
    must_agree("rings", RINGS, &ticks(32));
}
