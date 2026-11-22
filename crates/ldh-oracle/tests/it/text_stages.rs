//! Leaf lteG9C: a statement building more than four texts with copied
//! holes. Each such text is staged in a value of its own (ldh-lower
//! text_store.rs ▸ text_stage), and an inlined task's statements stage
//! past their caller's, whose values they may still read, so the RPG's
//! `act` → `hit_foe` → `msg` chain takes more than four. The layout places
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
