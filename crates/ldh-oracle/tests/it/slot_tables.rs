//! Leaf 3K5e5Q (rv178 F3): Op::SlotOf's slot tables are read with a full
//! 16-bit add (ldh-gb slots.rs), so they need no page alignment and must
//! not share the one-page section of K2's constant records.

use crate::rv114_probes::{must_agree, ticks};

/// Two pools of 70 slots, each subscripted: 280 bytes of slot tables.
const BIG_POOLS: &str = r#"game BigPools { target: dmg, edition: 1 }
actor A 8x8 {
  hp: u8 = 3
}
actor B 8x8 {
  hp: u8 = 4
}
pool aa: A[70]
pool bs: B[70]
var i: u8 = 0
var x: u8 = 0
scene S {
  spawn A in aa
  spawn B in bs
  loop {
    x = (aa[i]?.hp ?? 0) + (bs[i]?.hp ?? 0)
    i = (i + 1) % 70
    yield
  }
}
start S
"#;

#[test]
fn slot_tables_of_two_big_pools_build_and_agree() {
    must_agree("slottab-bigpools", BIG_POOLS, &ticks(4));
}
