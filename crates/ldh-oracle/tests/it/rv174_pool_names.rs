//! Review rv174 F2 (leaf ZZalo4): a pool no code spawns into, declared
//! before a used pool of the same kind, keeps its place in the kind's
//! slot numbering, so the used pool's actors have one name on both sides.

use crate::rv114_probes::{must_agree, ticks};

/// A pool no code spawns into, declared before one that is used: the
/// used pool's actors keep their names on both sides.
#[test]
fn rv174_unspawned_pool_before_a_used_one() {
    must_agree(
        "rv174-unspawned",
        r#"game Unspawned { target: dmg, edition: 1 }
actor F 8x8 {
  v: u8 = 1
}
pool idle: F[2]
pool used: F[2]
var s: u8 = 0
scene S {
  spawn F(v: 3) in used
  loop {
    for f in used {
      s +%= f.v
    }
    yield
  }
}
start S
"#,
        &ticks(4),
    );
}
