//! Review rvlow's finding: a `guard let`'s binder is a temporary that the
//! statement list must keep for the rest of its block. A reference's was
//! freed, so the next expression that needed a temporary overwrote it,
//! where the `else` does not wait.

use crate::rv114_probes::{must_agree, ticks};

/// The write through `g` lands on the actor it names, and the read after
/// a multiply is of that actor.
#[test]
fn rvlow_a_guarded_reference_survives_the_next_expression() {
    must_agree(
        "guard-ref-temp",
        r"game GuardRefTemp { target: dmg, edition: 1 }
var w: u16 = 5
actor T 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ts: T[2]
scene S {
  spawn T() in ts
  yield
  loop {
    guard let g = ts.first else { break }
    let k: u16 = w *% 31
    g.hp = 9
    w = k +% g.hp as u16
    yield
  }
  loop { yield }
}
start S
",
        &ticks(8),
    );
}
