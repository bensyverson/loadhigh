//! Leaf V2ggwo: what the lowering of a `race`'s `finally` refuses by name
//! or lowers
//! (finals.rs), and the abort entry phase 5 calls.

use crate::support::lower_text;

/// A recycle pool's spawn can replace a member whose trail waits in a
/// race, and the interpreter runs its `finally` at the spawn (ldh-interp
/// replaced.rs): refused until races65, now lowered, the replacing spawn
/// calling the kind's abort entries (ldh-gb recycle.rs; ldh-oracle's
/// race_rest.rs compares it with the interpreter).
#[test]
fn a_finally_in_a_kind_a_recycle_spawn_replaces_lowers() {
    let text = "game G { target: dmg, edition: 1 }
var f: u8 = 0
actor K 8x8 {
  race {
    wait 5
  } with {
    wait 9
  } finally {
    f += 1
  }
}
pool ks: K[1] recycle
scene S {
  every frame { spawn K in ks }
  loop { yield }
}
start S
";
    let p = lower_text("recycled", text).expect("lowers");
    assert!(p.kinds[0].trails.iter().any(|t| t.abort.is_some()));
}

/// Each trail with a race's `finally` names its abort entry, a block of
/// its own script; a branch's trail and a trail with none name none.
#[test]
fn a_trail_with_a_finally_names_its_abort_entry() {
    let text = "game G { target: dmg, edition: 1 }
var f: u8 = 0
scene S {
  on press a { f += 2 }
  race {
    wait 5
  } with {
    wait 9
  } finally {
    f += 1
  }
  loop { yield }
}
start S
";
    let p = lower_text("abort", text).expect("lowers");
    let s = &p.scenes[0];
    let named: Vec<bool> = s.trails.iter().map(|t| t.abort.is_some()).collect();
    assert_eq!(named.iter().filter(|&&b| b).count(), 1, "{named:?}");
    let t = s.trails.iter().find(|t| t.abort.is_some()).unwrap();
    assert!(matches!(t.trigger, ldh_ir::lir::Trigger::Main));
    let b = t.abort.unwrap();
    assert!(b < p.scripts[t.script].blocks.len());
}
