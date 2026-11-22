//! Leaf lteG9C: a statement building more than four texts with copied
//! holes. Each such text is staged in a value of its own (ldh-lower
//! text_store.rs ▸ text_stage), and a body lowered in place stages past
//! its caller's values, which it may still read; its sibling statements
//! share theirs (leaf qNgcnE: before, the RPG's `act` → `hit_foe` → `msg`
//! chain took more than four only because they did not). The layout places
//! as many as the most any statement takes, and never fewer than four, so
//! a program within the old four lays out as before. A trace carries no
//! text, so the box's cells are compared too. Names carry the `ts-`
//! prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_waits::box_series;

/// The RPG's shape: messages built in tasks inlined three deep, each a
/// template copying a text and a number.
const NESTED: &str = r#"game TsNested { target: dmg, edition: 1 }
var n: u8 = 1
var who: text = "BO"
task msg(t: text) {
  race { await say t } with { wait 30 }
}
task hit(d: u8) {
  await msg("{who} takes {d} damage.")
  if n > 1 { await msg("{who} is down at {n}!") }
}
task act(d: u8) {
  await msg("{who} attacks {d}!")
  await hit(d)
  await msg("{who} ends {n}.")
}
scene S {
  messages rows 4 at row 14
  loop {
    await act(n)
    n += 1
  }
}
start S
"#;

#[test]
fn messages_built_in_tasks_inlined_three_deep_agree() {
    must_agree("ts-nested", NESTED, &ticks(300));
    let at: Vec<u32> = (1..=9).map(|k| k * 31).collect();
    if let Some(d) = box_series("ts-nested-cells", NESTED, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Five texts staged at once, each a task's parameter read after the
/// tasks it calls have staged theirs: a staging value shared by two would
/// show the later text in place of the earlier.
const DEEP: &str = r#"game TsDeep { target: dmg, edition: 1 }
var n: u8 = 1
var who: text = "BO"
task show(t: text) {
  race { await say t } with { wait 20 }
}
task l4(t: text) {
  await show("{who} FOUR {n}")
  await show(t)
}
task l3(t: text) {
  await l4("{who} THREE {n}")
  await show(t)
}
task l2(t: text) {
  await l3("{who} TWO {n}")
  await show(t)
}
task l1(t: text) {
  await l2("{who} ONE {n}")
  await show(t)
}
scene S {
  messages rows 4 at row 14
  loop {
    await l1("{who} ZERO {n}")
    n += 1
  }
}
start S
"#;

#[test]
fn five_texts_staged_at_once_keep_apart() {
    must_agree("ts-deep", DEEP, &ticks(240));
    let at: Vec<u32> = (1..=11).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-deep-cells", DEEP, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Review rv244 F2: an inlined task's statements share their staging
/// values, above their caller's. Each task reads its text parameter after
/// later statements, and a nested task's, have staged theirs.
const SHARED: &str = r#"game TsShared { target: dmg, edition: 1 }
var n: u8 = 1
var who: text = "BO"
task show(t: text) {
  race { await say t } with { wait 20 }
}
task inner(x: text, d: u8) {
  await show("I1 {d}")
  await show("I2 {d}")
  await show(x)
}
task talk(w: text, d: u8) {
  await show("A {d}")
  await show("B {d}")
  await inner("X {d}", d)
  await show("C {d}")
  await show(w)
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    await talk("{who} Z {d}", d)
    n += 1
  }
}
start S
"#;

#[test]
fn a_task_s_statements_share_staging_values_above_its_parameters() {
    must_agree("ts-shared", SHARED, &ticks(340));
    let at: Vec<u32> = (1..=16).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-shared-cells", SHARED, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// The same for procs lowered in place (a `goto` places them), whose text
/// parameter is the address of the caller's staging value, not a copy: a
/// statement of the proc staging over it would change what `t` reads.
const PLACED: &str = r#"game TsPlaced { target: dmg, edition: 1 }
var n: u8 = 1
var note: text = ""
var mid: text = ""
var last: text = ""
proc inner(x: text, d: u8) {
  note = "I {d}"
  mid = x
  if n > 250 { goto T }
}
proc keep(t: text, d: u8) {
  note = "P {d}"
  inner("X {d}", d)
  last = t
  if n > 250 { goto T }
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    keep("Z {d}", d)
    race { await say last } with { wait 20 }
    race { await say mid } with { wait 20 }
    race { await say note } with { wait 20 }
    n += 1
  }
}
scene T {
  loop { yield }
}
start S
"#;

#[test]
fn a_placed_proc_s_statements_stage_above_its_text_parameter() {
    must_agree("ts-placed", PLACED, &ticks(260));
    let at: Vec<u32> = (1..=12).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-placed-cells", PLACED, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
