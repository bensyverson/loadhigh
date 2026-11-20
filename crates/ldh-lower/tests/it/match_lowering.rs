//! Leaf je3BX1: `match` lowers as a compare chain (patterns.md Errata
//! 105). Each arm is lowered from the state the chain left, so a wait in
//! one arm does not end what another arm reads; past the join, a local
//! held in a temporary is ended if any arm waited, as after an `if`
//! whose branch waits, and a read of it is refused by name.

use ldh_lower::LowerError;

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

#[test]
fn a_local_read_past_a_match_whose_arm_waits_is_refused() {
    match lower_text("after", READ_AFTER_A_WAITING_ARM) {
        Err(LowerError::Unsupported { what, at }) => {
            assert_eq!(what, "a local live across a wait (frames are not built)");
            assert_eq!(at, "after.ldh:11");
        }
        other => panic!("not refused: {other:?}"),
    }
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
