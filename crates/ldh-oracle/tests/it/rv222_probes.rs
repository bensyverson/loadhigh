//! Review rv222's probes of commit 86ff93d2 (leaf 0w3hq4): the shapes the
//! commit made lower that its own tests do not reach — a compound
//! assignment of an awaited task (Errata 399 still calls it refused; the
//! desugarer's hidden `let` is the lowered form), a task whose result is
//! a text or a record, the place of `xs[k] = await …` resolved after the
//! task, a negative menu `start`, and a menu at the 16-site cap. Each is
//! built through gbcli and compared with the interpreter tick by tick,
//! the text one's box cells too. Names carry the `rv222-` prefix:
//! must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_differences, box_series, input};

/// Errata 399's example of a shape "still refused by name"
/// (`a += await t(a)`): the desugarer hoists the effectful right side
/// into a hidden `let`, the exact form the commit lowers, so this lowers
/// and must agree. `n` is read after the task (the hidden `let` runs
/// first), so the task's own write to `n` joins the sum.
const COMPOUND: &str = r#"game Rv222Compound { target: dmg, edition: 1 }
var n: u8 = 0
task bump(x: u8) -> u8 {
  wait 1
  n = 7
  return x + 1
}
scene S {
  n = 3
  n += await bump(n)
  loop { yield }
}
start S
"#;

#[test]
fn a_compound_assign_of_an_awaited_task_agrees() {
    must_agree("rv222-compound", COMPOUND, &crate::rv114_probes::ticks(6));
}

/// A task whose result is a text (a frame `ret` slot of a descriptor
/// number and copies), said in a box in the game font: the box's cells
/// compared at a tick after each say.
const TASK_TEXT: &str = r#"game Rv222TaskText { target: dmg, edition: 1 }
var step: u8 = 0
task mk(k: u8) -> text {
  wait 1
  if k == 0 { return "HI" }
  return "NO"
}
scene S {
  messages rows 4 at row 14
  wait 1
  let u = await mk(0)
  await say u speed max
  step = 1
  let v = await mk(1)
  await say v speed max
  step = 2
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_returning_a_text_agrees() {
    must_agree(
        "rv222-task-text",
        TASK_TEXT,
        &crate::rv114_probes::ticks(10),
    );
    if let Some(d) = box_series("rv222-task-text", TASK_TEXT, &[], &[4, 8], 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A task whose result is a record: its leaves copied out of the frame
/// after the body.
const TASK_RECORD: &str = r#"game Rv222TaskRecord { target: dmg, edition: 1 }
record P { a: u8, b: u8 }
var total: u16 = 0
task mk(n: u8) -> P {
  wait 1
  return P(a: n, b: n * 2)
}
scene S {
  let p = await mk(3)
  total = p.a as u16 * 10 + p.b as u16
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_returning_a_record_agrees() {
    must_agree(
        "rv222-task-record",
        TASK_RECORD,
        &crate::rv114_probes::ticks(6),
    );
}

/// `xs[k] = await …`: the desugarer hoists the await into a hidden
/// `let`, and the place is resolved after the task (04 ▸ 6), so the
/// index the task moved names the cell that takes the result.
const PLACE_ORDER: &str = r#"game Rv222PlaceOrder { target: dmg, edition: 1 }
var xs: u8[3]
var k: u8 = 0
task shift() -> u8 {
  wait 1
  k = 2
  return 9
}
scene S {
  xs[k] = await shift()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_awaited_tasks_place_is_resolved_after_the_task() {
    must_agree(
        "rv222-place-order",
        PLACE_ORDER,
        &crate::rv114_probes::ticks(5),
    );
}

/// An `await` in a `for` body over an array: the body's waits store to
/// the trail's record (the loop's counter), and the item is read from the
/// array's snapshot, before the task's argument store and again after the
/// wait. A pool `for`'s item is a slot base, which does not survive a
/// wait, so that shape is refused by name
/// (rv222_probes.rs in ldh-lower).
const FOR_AWAIT: &str = r#"game Rv222ForAwait { target: dmg, edition: 1 }
var xs: u8[3]
var total: u8 = 0
task one(k: u8) -> u8 {
  wait 1
  return k + 1
}
scene S {
  xs[0] = 5
  xs[1] = 7
  xs[2] = 9
  for x in xs {
    let r = await one(x)
    total += r + x
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_awaited_task_in_an_array_for_body_agrees() {
    must_agree(
        "rv222-for-await",
        FOR_AWAIT,
        &crate::rv114_probes::ticks(10),
    );
}

/// A menu whose `start` is negative: item 0's site, where the
/// interpreter's `usize::try_from` clamps to 0 (menu.rs ▸ menu_run).
const NEG_START: &str = r#"game Rv222NegStart { target: dmg, edition: 1 }
var pos: i8 = -1
var picked: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  let c = await menu ["ONE", "TWO"] start pos
  match c {
    .Pick(i) => { picked = i as u8 + 1 }
    .Back => { picked = 50 }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_negative_menu_start_agrees() {
    let keys: Vec<(u32, &[&str])> = vec![(3, &["a"])];
    must_agree("rv222-neg-start", NEG_START, &input(8, &keys));
    if let Some(d) = box_differences("rv222-neg-start", NEG_START, &keys, 4, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A menu whose `start` names a disabled item: the site lays its cursor
/// on the next enabled one, as the interpreter's `first_from` skips it.
/// menu_starts.rs's STARTS claims this case ("onto the disabled item"),
/// but its schedule's `pos` never reaches the item: this probe is the
/// case it describes.
const DIS_START: &str = r#"game Rv222DisStart { target: dmg, edition: 1 }
var pos: u8 = 1
var picked: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  let c = await menu ["ONE", "TWO", "THREE"] start pos disabled [1]
  match c {
    .Pick(i) => { picked = i as u8 + 1 }
    .Back => { picked = 50 }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menu_starting_on_a_disabled_item_agrees() {
    let keys: Vec<(u32, &[&str])> = vec![(3, &["a"])];
    must_agree("rv222-dis-start", DIS_START, &input(8, &keys));
    if let Some(d) = box_differences("rv222-dis-start", DIS_START, &keys, 4, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A menu at the 16-site cap: a pick of 4 values (its texts) times a
/// run-time `start` of 4 items, both moving between awaits.
const SIXTEEN: &str = r#"game Rv222Sixteen { target: dmg, edition: 1 }
let WORDS = ["AA", "BB", "CC", "DD"]
var lang: u8 = 0
var pos: u8 = 0
var picked: u16 = 0
var rounds: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu [WORDS[lang], WORDS[lang], WORDS[lang], WORDS[lang]] start pos
    match c {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        pos = i
        lang = (lang + 1) % 4
      }
      .Back => { pos += 1 }
    }
    rounds += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menu_at_the_sixteen_site_cap_agrees() {
    let keys: Vec<(u32, &[&str])> = vec![
        (3, &["a"]),
        (9, &["b"]),
        (15, &["down"]),
        (21, &["a"]),
        (27, &["b"]),
        (33, &["a"]),
    ];
    must_agree("rv222-sixteen", SIXTEEN, &input(40, &keys));
    if let Some(d) = box_series("rv222-sixteen", SIXTEEN, &keys, &[10, 22, 34], 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
