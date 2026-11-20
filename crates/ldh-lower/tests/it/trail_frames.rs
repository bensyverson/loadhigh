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
