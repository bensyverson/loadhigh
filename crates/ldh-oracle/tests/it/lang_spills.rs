//! Leaf CF81Kl: an expression (or the `let`s live beside it) needing more
//! than the eight bytes of HRAM temporaries (patterns.md §1's `hT0`…`hT7`):
//! the bytes past them live in a static spill area of the script or
//! routine (06 ▸ Frames: a static frame per routine; a script's code runs
//! to its wait unentered, D-EVENT-CYCLE keeping an `emit` from entering
//! it again). Built through gbcli and compared with the interpreter tick
//! by tick.

use crate::rv114_probes::{must_agree, ticks};

/// The scroller's Walker shape: `px` locals held across a `fn` call whose
/// arguments need more temporaries of their own, in a pooled actor (two
/// slots run the one script, its spill area shared between their turns),
/// a sum of many `px` terms, an `emit` with `let`s past eight bytes live
/// across it, and a `fn` whose own body needs a spill.
const WALKER: &str = r#"game Spills { target: dmg, edition: 1 }
var seen: u16 = 0
var heard: u8 = 0
var sum: px = 0
fn probe(m: u8, x: px, y: px) -> bool {
  return (x as i16) + (y as i16) + (m as i16) > 100
}
fn wide(a: px, b: px) -> px {
  let p = a + 1
  let q = b + 2
  let r = a - b
  return p + q + r + (a - 3)
}
actor Walker 16x16 {
  dir: i8 = 1
  hits: u8 = 0
  every frame {
    let ax = if dir > 0 { pos.x + 16 } else { pos.x - 1 }
    let wall = probe(2, ax, pos.y + 8)
    let ground = probe(3, ax, pos.y + 16)
    if wall || !ground { dir = -dir }
    if dir > 0 { pos.x += 0.5 } else { pos.x -= 0.5 }
    if wall { hits +%= 1 }
    let a = pos.x + 1
    let b = pos.y + 2
    let c = a + b
    emit ping
    sum = a + b + c + (pos.x - 3) + wide(a, b)
  }
}
pool walkers: Walker[2]
scene S {
  on ping { heard +%= 1 }
  spawn Walker(pos: (40, 50)) in walkers
  spawn Walker(pos: (60, 30), dir: -1) in walkers
  loop {
    seen +%= 1
    yield
  }
}
start S
"#;

#[test]
fn an_expression_past_eight_bytes_of_temporaries_agrees_with_the_interpreter() {
    must_agree("spill-walker", WALKER, &ticks(40));
}
