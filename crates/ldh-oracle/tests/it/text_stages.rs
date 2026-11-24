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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_messages_built_in_tasks_inlined_three_deep_agree() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_five_texts_staged_at_once_keep_apart() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_s_statements_share_staging_values_above_its_parameters() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_placed_proc_s_statements_stage_above_its_text_parameter() {
    must_agree("ts-placed", PLACED, &ticks(260));
    let at: Vec<u32> = (1..=12).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-placed-cells", PLACED, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Review rv247 F1: a K1 routine's statements stage above every value
/// its callers have staged at the call, which its text parameters may
/// point at, however deep the calls nest. Each routine here is over 16
/// ops, so ldh-opt's default passes keep it a routine
/// ([`ROUTINES_INLINED`] is the same program small enough to inline).
const ROUTINES: &str = r#"game TsRoutines { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
var note: text = ""
var mid: text = ""
var last: text = ""
proc inner(x: text, d: u8) {
  note = "I {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  mid = x
}
proc keep(t: text, d: u8) {
  note = "P {d}"
  inner("X {d}", d)
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  last = t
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
start S
"#;

#[test]
fn a_routine_and_the_routine_it_calls_stage_above_their_text_parameters() {
    let parses = vec![ldh_syntax::check("p.ldh", ROUTINES)];
    let lir = ldh_lower::lower(&ldh_check::check(&parses)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(lir.routines.len(), 2, "keep and inner are routines");
    let lir = crate::built_roms::optimized(lir);
    assert_eq!(lir.routines.len(), 2, "keep and inner stay routines");
    let at: Vec<u32> = (1..=12).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-routines-cells", ROUTINES, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// [`ROUTINES`] with each routine small enough for ldh-opt to inline:
/// the staging was chosen when they were lowered as routines.
const ROUTINES_INLINED: &str = r#"game TsInlined { target: dmg, edition: 1 }
var n: u8 = 1
var note: text = ""
var mid: text = ""
var last: text = ""
proc inner(x: text, d: u8) {
  note = "I {d}"
  mid = x
}
proc keep(t: text, d: u8) {
  note = "P {d}"
  inner("X {d}", d)
  last = t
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
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_inlined_routines_stage_above_their_text_parameters() {
    let at: Vec<u32> = (1..=12).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-inlined-cells", ROUTINES_INLINED, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A routine called from several sites stages above the most any of
/// them has staged: the first site stages one value, the second two,
/// and the routine reads the second's second value after staging. And
/// a routine called from a placed proc (a `goto` places it), from an
/// awaited task and in a `cut`, each above its own caller's values.
const SITES: &str = r#"game TsSites { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
var who: text = "BO"
var note: text = ""
var mid: text = ""
var last: text = ""
proc pair(a: text, b: text, d: u8) {
  note = "P {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  mid = a
  last = b
}
proc relay(t: text, d: u8) {
  note = "R {d}"
  pair(t, "Q {d}", d)
  if n > 250 { goto T }
}
task act(d: u8) {
  pair("T {d}", "U {d}", d)
  race { await say mid } with { wait 20 }
  race { await say last } with { wait 20 }
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    pair(who, "C {d}", d)
    race { await say last } with { wait 20 }
    pair("A {d}", "B {d}", d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    relay("Y {d}", d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    await act(d)
    cut { pair("V {d}", "W {d}", d) }
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    n += 1
  }
}
scene T {
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_routine_stages_above_every_site_that_calls_it() {
    let at: Vec<u32> = (1..=24).map(|k| k * 21).collect();
    if let Some(d) = box_series("ts-sites-cells", SITES, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
