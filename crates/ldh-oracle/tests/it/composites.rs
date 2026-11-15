//! Leaf nKrsTG: records and vectors held in fields, `var`s and constants,
//! as the platformer's Hero holds `vel: vel2` and `body: platformer.State`
//! (crates/ldh-lower/src/composite.rs): each leaf read and written by
//! path, a whole record assigned from a construction, a whole vector from
//! a top-level `let`, and a `let` of a record copied before its source
//! changes. Built through gbcli and compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const COMPOSITES: &str = r"game Composites { target: dmg, edition: 1 }
record Tune { step: fx, cap: fx, n: u8 = 3 }
record Inner { a: u8 = 7, b: i8 = -2 }
record St { lit: bool = false, left: u8 = 0, inner: Inner = Inner() }
let TUNE = Tune(step: 0.25, cap: 1.5)
let HOME: v2 = (8, 16)
var gv: vel2 = (0, 0)
var kept: u8 = 0
actor A 8x8 {
  vel: vel2 = (0.5, -1)
  st: St = St()
  every frame {
    vel.x += TUNE.step
    if vel.x > TUNE.cap { vel.x = TUNE.cap }
    pos.x += vel.x
    let before = st
    st.left += TUNE.n
    st.inner.b -= 1
    kept = before.left
    if st.left > 20 {
      st = St(lit: true)
      pos = HOME
      vel = (0, -1)
    }
    gv = vel
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

/// Thirty ticks: two resets of `st`, `pos` and `vel`, so every path, the
/// constructions and the constants are each compared after a change.
#[test]
fn records_and_vectors_in_fields_agree_with_the_interpreter() {
    must_agree("composites", COMPOSITES, &ticks(30));
}
