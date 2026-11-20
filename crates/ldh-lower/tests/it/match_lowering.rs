//! Leaf je3BX1: `match` lowers as a compare chain (patterns.md Errata
//! 105). Each arm is lowered from the state the chain left, so a wait in
//! one arm does not end what another arm reads; past the join, a local
//! held in a temporary is ended if any arm waited, as after an `if`
//! whose branch waits, so a read of it keeps the local in its owner's
//! storage (trail_frames.rs).

use crate::support::lower_text;

const READ_AFTER_A_WAITING_ARM: &str = "game P { target: dmg, edition: 1 }
var n: u8 = 0
var q: u8 = 0
scene S {
  loop {
    let step = n % 4
    match n % 2 {
      0 => { wait 2 }
      _ => { q += step }
    }
    q +%= step
    n += 1
    yield
  }
}
start S
";

/// Leaf 8jXhZR: this was refused by name while no frame kept a script's
/// locals; `step` now lives in the scene's storage across the arm's wait
/// (patterns.md Errata 157), its one byte and no more.
#[test]
fn a_local_read_past_a_match_whose_arm_waits_is_kept_in_storage() {
    crate::support::lowers_with_stored(READ_AFTER_A_WAITING_ARM, 1);
}

/// The same local read in the arm that does not wait, and none read past
/// the join, lowers.
#[test]
fn a_local_read_in_an_arm_beside_one_that_waits_lowers() {
    let text = READ_AFTER_A_WAITING_ARM.replace("    q +%= step\n", "");
    if let Err(e) = lower_text("beside", &text) {
        panic!("refused: {e}");
    }
}
