//! Leaf 8jXhZR: only a script's locals live across a wait take storage
//! (patterns.md Errata 157), so a game whose every local dies in its tick
//! keeps the WRAM it had; and a reference held across a wait is a stored
//! reference (ends.rs ▸ stores_ref).

use ldh_ir::lir;

use crate::support::{lower, lower_text};

fn stored_local_bytes(p: &lir::Program) -> usize {
    p.kinds
        .iter()
        .flat_map(|k| &k.fields)
        .chain(p.scenes.iter().flat_map(|s| &s.fields))
        .filter(|f| f.name.starts_with("local@"))
        .count()
}

#[test]
fn the_fixture_games_keep_no_local_across_a_wait() {
    for name in ["pong", "plat", "das", "event"] {
        assert_eq!(stored_local_bytes(&lower(name)), 0, "{name}");
    }
}

/// A local read only before the wait, and one bound after it, take no
/// byte; the one read after the wait takes its own two.
#[test]
fn only_the_local_a_wait_separates_from_its_use_is_stored() {
    let text = "game P { target: dmg, edition: 1 }
var out: u16 = 0
scene S {
  loop {
    let before: u8 = 3
    out = before as u16
    let kept: u16 = out + 1
    yield
    let after: u8 = 4
    out = kept + after as u16
  }
}
start S
";
    let p = lower_text("p", text).expect("lowers");
    assert_eq!(stored_local_bytes(&p), 2);
}

/// Each slot of a pool keeps its own: the local is a field of the kind's
/// slot, not of the scene.
#[test]
fn a_pooled_actors_local_is_a_field_of_its_slot() {
    let text = "game P { target: dmg, edition: 1 }
var out: u8 = 0
actor K 8x8 {
  loop {
    let k: u8 = out
    yield
    out = k + 1
  }
}
pool ks: K[3]
scene S {
  spawn K() in ks
  loop { yield }
}
start S
";
    let p = lower_text("p", text).expect("lowers");
    let k = crate::support::kind(&p, "K");
    assert_eq!(
        k.fields
            .iter()
            .filter(|f| f.name.starts_with("local@"))
            .count(),
        1
    );
    assert_eq!(stored_local_bytes(&p), 1);
}

/// A menu's `.Pick(i)` binder, read after a wait in its arm, is kept like
/// any local a wait separates from its use (paint DX: `let c = await menu`,
/// `match c { .Pick(i) => { wait 4; … i … } }` checked and ran, then failed
/// to build).
#[test]
fn a_match_arm_binder_read_after_a_wait_is_stored() {
    let text = "game P { target: dmg, edition: 1 }
var pick: u8 = 0
scene S {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\"] at (4, 14)
  match c {
    .Pick(i) => {
      wait 4
      pick = i
    }
    .Back => { pick = 9 }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).expect("lowers");
    assert_eq!(stored_local_bytes(&p), 1);
}

/// The same binder from an `if let`, and from a `guard let`, the wait in
/// the body or after the guard.
#[test]
fn an_if_let_and_a_guard_let_binder_read_after_a_wait_are_stored() {
    let if_let = "game P { target: dmg, edition: 1 }
var pick: u8 = 0
scene S {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\"] at (4, 14)
  if let .Pick(i) = c {
    wait 4
    pick = i
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", if_let).expect("an if let lowers");
    assert_eq!(stored_local_bytes(&p), 1);
    let guard = "game P { target: dmg, edition: 1 }
var pick: u8 = 0
scene S {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\"] at (4, 14)
  guard let .Pick(i) = c else { goto S }
  wait 4
  pick = i
  loop { yield }
}
start S
";
    let p = lower_text("p", guard).expect("a guard let lowers");
    assert_eq!(stored_local_bytes(&p), 1);
}

/// A binder never read after a wait takes no byte, and a guard reading the
/// binder is unchanged.
#[test]
fn a_match_arm_binder_a_wait_does_not_separate_from_its_use_takes_no_byte() {
    let text = "game P { target: dmg, edition: 1 }
var pick: u8 = 0
scene S {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\"] at (4, 14)
  match c {
    .Pick(i) if i > 0 => {
      pick = i
      wait 4
    }
    .Pick(i) => { pick = i }
    .Back => { pick = 9 }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).expect("lowers");
    assert_eq!(stored_local_bytes(&p), 0);
}
