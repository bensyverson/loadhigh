//! A reference held across a spawn that replaces its member on the ROM
//! (leaf NTixAa, review rv159 F1; 04 ▸ 3 ▸ Recycling pools: a replaced
//! member's generation is bumped at the statement, so every reference
//! held to it reads `none` from then on). The replacing spawn frees and
//! refills a slot mid-tick, so a program with a `recycle` pool keeps its
//! references in the checked form (refs.rs ▸ RefForm::of), and a
//! reference the lowering holds as an address alone gets its slot's
//! generation when it is bound, not when it is used (patterns.md Errata
//! 116). Each probe either agrees or is refused by name.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A `for` item copied into a local before the body's spawn replaces it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_local_copy_of_a_for_item_reads_none_after_its_replacement() {
    let src = r#"game RrForLet { target: dmg, edition: 1 }
var k: u8 = 0
var got: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
proc look(h: Spark?) {
  if let x = h { got += x.v }
}
scene S {
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
    if k == 4 {
      for s in sparks {
        let h: Spark? = s
        spawn Spark(v: 50) in sparks
        look(h)
      }
    }
  }
  loop { yield }
}
start S
"#;
    must_agree("rr-forlet", src, &ticks(7));
}

/// A `for` item compared after the body's spawn replaces it with a local
/// copy taken before, then passed on: both read `none`, so they are equal
/// and the item passes nothing.
#[test]
fn a_for_item_reads_none_after_its_replacement() {
    let src = r#"game RrForSame { target: dmg, edition: 1 }
var k: u8 = 0
var got: u8 = 0
var same: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
proc look(h: Spark?) {
  if let x = h { got += x.v }
}
scene S {
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
    if k == 4 {
      for s in sparks {
        let h: Spark? = s
        spawn Spark(v: 50) in sparks
        if h == s { same += 1 }
        look(s)
      }
    }
  }
  loop { yield }
}
start S
"#;
    must_agree("rr-forsame", src, &ticks(7));
}

/// A task's actor parameter, its member replaced by a spawn in the task's
/// body: the interpreter reads it `none` from then on.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_actor_parameter_reads_none_after_its_replacement() {
    let src = r#"game RrTask { target: dmg, edition: 1 }
var k: u8 = 0
var got: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[1] recycle
proc look(h: Spark?) {
  if let x = h { got += x.v }
}
var keep: Spark? = none
task t(s: Spark) {
  spawn Spark(v: 50) in sparks
  look(s)
  wait 1
}
task outer(h: Spark?) {
  if let x = h { await t(x) }
  wait 1
}
scene S {
  loop {
    k += 1
    if k == 2 { spawn Spark(v: 5) in sparks }
    if k == 3 {
      for s in sparks { keep = s }
    }
    if k == 4 { await outer(keep) }
    yield
  }
}
start S
"#;
    must_agree("rr-task", src, &ticks(7));
}

/// An `on hit` binder whose member the handler's spawn replaces. Refused
/// today, since a use of a binder is not lowered as a value; when it is,
/// the binder needs its generation at the handler's entry.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_hit_binder_reads_none_after_its_replacement() {
    let src = r#"game RrHit { target: dmg, edition: 1 }
var got: u8 = 0
var n: u8 = 0
actor A 8x8 {
  on hit B as b {
    n += 1
    if n == 1 {
      spawn B(pos: (80, 80), v: 7) in bs
      look(b)
    }
  }
}
actor B 8x8 {
  v: u8 = 3
}
pool bs: B[1] recycle
proc look(h: B?) {
  if let x = h { got += x.v }
}
scene S {
  spawn A(pos: (8, 8))
  spawn B(pos: (10, 8)) in bs
  loop { wait 1 }
}
start S
"#;
    agrees_or_is_refused("rr-hit", src, &ticks(6), "`on hit` binder");
}
