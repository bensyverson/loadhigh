//! Review rv248's probes of fe2789e0 (text waits share a slot per
//! (owner, trail)) and 93d201b9 (long copies as loops). Names carry the
//! `rv248-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::input;

/// Two members of one pooled kind each wait at a menu of their own at the
/// same time: one (owner, trail) key, two records, so one shared state.
const POOL_MENUS: &str = r#"game Rv248Pool { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
actor K 8x8 {
  id: u8 = 0
  loop {
    if id == 0 {
      let c = await menu ["AA", "BB"] at (1, 2)
      match c {
        .Pick(i) => { a = a *% 3 +% i +% 1 }
        .Back => { a += 50 }
      }
    } else {
      let c = await menu ["CC", "DD", "EE"] at (10, 2)
      match c {
        .Pick(i) => { b = b *% 5 +% i +% 1 }
        .Back => { b += 70 }
      }
    }
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv248_two_pool_members_wait_at_menus_at_once() {
    let keys: [&[&str]; 8] = [
        &["down"],
        &["a"],
        &["down"],
        &["down"],
        &["a"],
        &["b"],
        &["up"],
        &["a"],
    ];
    let presses: Vec<(u32, &[&str])> = (1..).map(|k| k * 8).zip(keys).collect();
    crate::rv114_probes::agrees_or_is_refused(
        "rv248-pool",
        POOL_MENUS,
        &input(10 * 8, &presses),
        "pooled kind",
    );
}

/// The same with says: two members of one pooled kind type at once.
const POOL_SAYS: &str = r#"game Rv248PoolSay { target: dmg, edition: 1 }
var a: u8 = 0
actor K 8x8 {
  id: u8 = 0
  if id == 0 {
    await say "FIRST MEMBER SAYS A LONG LINE HERE"
    a += 1
  } else {
    await say "SECOND"
    a += 10
  }
  loop { yield }
}
pool ks: K[2]
scene S {
  messages rows 2 at row 14
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv248_two_pool_members_say_at_once() {
    let keys: [&[&str]; 4] = [&["a"], &["a"], &["a"], &["a"]];
    let presses: Vec<(u32, &[&str])> = (1..).map(|k| k * 30).zip(keys).collect();
    crate::rv114_probes::agrees_or_is_refused(
        "rv248-poolsay",
        POOL_SAYS,
        &input(6 * 30, &presses),
        "pooled kind",
    );
}

/// A race's first branch is aborted mid-say by its later branch; the
/// trail's next site, a menu sharing the say's state, starts at once, and
/// again after a dialog whose choice is aborted.
const ABORTED: &str = r#"game Rv248Abort { target: dmg, edition: 1 }
var n: u8 = 0
var w: u8 = 0
scene S {
  messages rows 4 at row 14
  loop {
    race {
      await say "A SAY LONG ENOUGH TO BE CUT OFF BEFORE IT ENDS ITS PAGE"
      n += 100
    } with {
      wait 7
    }
    let c = await menu ["P", "Q", "R"] at (12, 15)
    match c {
      .Pick(i) => { n = n *% 3 +% i +% 1 }
      .Back => { n += 9 }
    }
    race {
      let d = await dialog "CHOOSE" choice ["YES", "NO"]
      match d {
        .Pick(i) => { w += i +% 1 }
        .Back => { w += 5 }
      }
    } with {
      wait 20
    }
    await say "AFTER" speed max
    w += 1
  }
}
start S
"#;

#[test]
fn rv248_an_aborted_say_then_a_menu_on_its_state() {
    let keys: [&[&str]; 9] = [
        &["down"],
        &["a"],
        &["a"],
        &["down"],
        &["a"],
        &["a"],
        &["b"],
        &["a"],
        &["a"],
    ];
    let presses: Vec<(u32, &[&str])> = (1..).map(|k| k * 9).zip(keys).collect();
    must_agree("rv248-abort", ABORTED, &input(12 * 9, &presses));
}

/// Copies at the loop's chunk boundaries: 256 bytes (one chunk whose end
/// byte equals its start), 257, 512 and 513 from absolute places, after
/// writes to the first and last bytes and both sides of each 256 mark
/// (records of arrays, since an index is one byte).
const CHUNKS: &str = r"game Rv248Chunks { target: dmg, edition: 1 }
record A { lo: u16[128], hi: u16[128], z: u8 }
record E { xs: u8[256], z: u8 }
var a: A = A(lo: [for i in 0..128: 11], hi: [for i in 0..128: 300], z: 9)
var b: A = A(lo: [for i in 0..128: 0], hi: [for i in 0..128: 0], z: 0)
var c: u8[256] = [for i in 0..256: 7]
var d: u8[256] = [for i in 0..256: 0]
var e: E = E(xs: [for i in 0..256: 6], z: 4)
var f: E = E(xs: [for i in 0..256: 0], z: 0)
var g: u16[256] = [for i in 0..256: 3]
var h: u16[256] = [for i in 0..256: 0]
scene S {
  every frame {
    a.lo[0] +%= 1
    a.lo[127] +%= 2
    a.hi[0] +%= 3
    a.hi[127] +%= 4
    a.z +%= 5
    b = a
    c[0] +%= 1
    c[255] +%= 9
    d = c
    e.xs[255] +%= 1
    e.xs[0] +%= 3
    e.z +%= 2
    f = e
    g[255] +%= 1
    g[128] +%= 2
    g[127] +%= 4
    g[0] +%= 700
    h = g
  }
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv248_copies_at_chunk_boundaries_agree() {
    let asm = crate::built_roms::lowered("rv248-chunks", CHUNKS)
        .expect("emits")
        .1;
    // Each copy must be a loop, or this probe never reaches copy_runs.
    // 513 bytes are three loops (256, 256, 1), 257 two, 512 two, 256 one.
    assert_eq!(asm.matches("\tld [bc], a\n").count(), 8, "{asm}");
    must_agree("rv248-chunks", CHUNKS, &crate::rv114_probes::ticks(3));
}

/// A record with a 200-byte array field, walked: each item read through
/// the snapshot's pointer (an item past 255 bytes is refused for its
/// temporaries, so a run through a pointer never passes one chunk), and a
/// record of u16 fields (two-byte pieces) through the pointer.
const BIG_ITEMS: &str = r"game Rv248BigItems { target: dmg, edition: 1 }
record R { xs: u8[200], k: u8 }
record W { p: u16, q: u16, r: u16 }
let x0: u8[200] = [for i in 0..200: (i % 11) as u8]
let x1: u8[200] = [for i in 0..200: (i % 13) as u8]
var party: R[2] = [R(xs: x0, k: 1), R(xs: x1, k: 2)]
var ws: W[2] = [W(p: 1000, q: 2000, r: 3), W(p: 40000, q: 5, r: 700)]
var seen: u16 = 0
var wsum: u16 = 0
scene S {
  loop {
    for (i, m) in party {
      party[i].xs[0] +%= 1
      party[i].xs[199] +%= 2
      party[i].xs[128] +%= 5
      wait 1
      seen = m.xs[0] as u16 + m.xs[127] as u16 * 2 + m.xs[128] as u16 * 3 + m.xs[199] as u16 * 5 + m.k as u16 * 7
    }
    for (j, w) in ws {
      ws[j].p +%= 3
      wait 1
      wsum = w.p +% w.q +% w.r
    }
  }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv248_big_items_through_a_pointer_agree() {
    let asm = crate::built_roms::lowered("rv248-big", BIG_ITEMS)
        .expect("emits")
        .1;
    assert!(asm.matches("\tld [bc], a\n").count() >= 2, "no loops");
    must_agree("rv248-big", BIG_ITEMS, &crate::rv114_probes::ticks(12));
}
