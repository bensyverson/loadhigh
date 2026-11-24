//! Review rv222's probes of commit 86ff93d2 (leaf 0w3hq4): a task's
//! awaited value, a stored text in a declared font, a menu's run-time
//! start. Each asserts what patterns.md Errata 399-401 claim, or names
//! what still refuses; the oracle side of each is in
//! crates/ldh-oracle/tests/it/rv222_probes.rs and
//! crates/ldh/tests/it/rv222_probes.rs.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

fn text(body: &str) -> String {
    format!("{HEAD}{body}")
}

fn refused_as(body: &str, want: &str) {
    match lower_text("rv222", &text(body)) {
        Err(LowerError::Unsupported { what, .. }) => assert_eq!(what, want),
        other => panic!("not refused as {want}: {other:?}"),
    }
}

fn lowers(body: &str) {
    lower_text("rv222", &text(body)).unwrap_or_else(|e| panic!("does not lower: {e}"));
}

/// Errata 399 says an `await` anywhere else in an expression
/// (`a += await t(a)`, review rv151) "is still refused by name". The
/// desugarer hoists an effectful right side into a hidden `let`, which is
/// exactly the statement form this commit lowers, so the claim is probed:
/// if this lowers, the errata's refusal list is stale and the shape needs
/// an agreement test (the oracle probe `rv222-compound` is it).
#[test]
fn a_compound_assign_of_an_awaited_task_lowers() {
    lowers(
        "var n: u8 = 0
task bump(x: u8) -> u8 {
  wait 1
  return x + 1
}
scene S {
  n += await bump(n)
  loop { yield }
}
start S
",
    );
}

/// A plain assignment whose right side is an `await` inside a larger
/// expression never reaches the lowering: the parser refuses `await`
/// mid-expression as D-RESERVED-NAME, so the lowering's "an `await` as a
/// value" (values.rs) is defense in depth behind the checker, reached only
/// by a hand-made tree.
#[test]
fn an_await_inside_a_sum_is_refused_by_the_checker() {
    let parse = ldh_syntax::check(
        "rv222.ldh",
        &text(
            "task one() -> u8 {
  wait 1
  return 1
}
var n: u8 = 0
scene S {
  n = (await one()) + 2
  loop { yield }
}
start S
",
        ),
    );
    let said = parse
        .errors()
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>();
    assert!(
        said.iter()
            .any(|m| m.contains("`await` is a reserved word")),
        "{said:?}"
    );
}

/// Errata 401: a menu laid out as more than 16 sites is refused by name,
/// a site per value of its run-time `start` times its texts' picks. A
/// pick of 8 values combined with a run-time start over 3 items is 24.
#[test]
fn a_menu_of_more_than_sixteen_pick_and_start_sites_is_refused() {
    let words: Vec<String> = (0..8).map(|i| format!("\"W{i}\"")).collect();
    let words = words.join(", ");
    refused_as(
        &format!(
            "let WORDS = [{words}]
var lang: u8 = 0
var pos: u8 = 0
scene S {{
  let c = await menu [WORDS[lang], WORDS[lang], WORDS[lang]] start pos
  loop {{ yield }}
}}
start S
"
        ),
        "a menu laid out as more than 16 sites (a site per value of its run-time `start`, times its texts' picks)",
    );
}

/// The same product at exactly 16 sites (a pick of 4 values over a
/// run-time start of 4 items) lowers: the cap is enforced, not widened.
#[test]
fn sixteen_pick_and_start_sites_lower() {
    lowers(
        "let WORDS = [\"A\", \"B\", \"C\", \"D\"]
var lang: u8 = 0
var pos: u8 = 0
scene S {
  let c = await menu [WORDS[lang], WORDS[lang], WORDS[lang], WORDS[lang]] start pos
  loop { yield }
}
start S
",
    );
}

/// A task whose result is a text: its frame's `ret` slot is a text value
/// (a descriptor number and its copies, composite.rs ▸ `Type::Text`), so
/// the value crosses the resume. Agreement: the oracle probe
/// `rv222-task-text`.
#[test]
fn a_task_returning_a_text_lowers() {
    lowers(
        "var w: text = \"GO\"
task mk() -> text {
  wait 1
  return \"HI\"
}
scene S {
  let u = await mk()
  w = u
  loop { yield }
}
start S
",
    );
}

/// A task whose result is a record: the frame's `ret` slot holds its
/// leaves. Agreement: the oracle probe `rv222-task-record`.
#[test]
fn a_task_returning_a_record_lowers() {
    lowers(
        "record P { a: u8, b: u8 }
task mk(n: u8) -> P {
  wait 1
  return P(a: n, b: n * 2)
}
var total: u16 = 0
scene S {
  let p = await mk(3)
  total = p.a as u16 + p.b as u16
  loop { yield }
}
start S
",
    );
}

/// Errata 399's correction: a task with a value lowers, but its `await`
/// in a pooled kind's code is still refused (a frame per slot is not
/// built). sok_refusals.rs covers the bare `await`; this is the value
/// form the commit made reachable.
#[test]
fn a_task_with_a_value_in_a_pooled_kinds_code_is_still_refused() {
    refused_as(
        "var n: u8 = 0
actor M 8x8 {
  on press a { let r = await bump() }
}
pool ms: M[2]
task bump() -> u8 {
  wait 1
  return 3
}
scene S {
  spawn M() in ms
  loop { yield }
}
start S
",
        "an `await` in a pooled kind's code (a task's frame per slot is not built)",
    );
}

/// Errata 399's correction: a task with a value's `await` in a `for` body
/// is still refused — for a `for` whose item is a slot base that does not
/// survive the wait (a pool's). A range `for`'s counter lives in the
/// trail's record and an array `for`'s item is snapshotted, so their
/// bodies await (as the bare form's always have; the oracle probe
/// `rv222-for-await` is the array one's agreement test).
#[test]
fn a_task_with_a_value_in_a_pool_for_body_is_still_refused() {
    refused_as(
        "var n: u8 = 0
actor M 8x8 {
  hp: u8 = 1
}
pool ms: M[2]
task one() -> u8 {
  wait 1
  return 1
}
scene S {
  spawn M() in ms
  spawn M() in ms
  for m in ms {
    n = await one()
  }
  loop { yield }
}
start S
",
        "an `await` in a `for` body",
    );
}

/// A `menu targets` reads its items at run time, so a run-time `start`
/// does not reach the start machinery: the targets refusal stands (since
/// leaf FNLNGa lowered `menu targets`, the refusal of its `start` and
/// `disabled`).
#[test]
fn a_targets_menu_with_a_run_time_start_keeps_its_own_refusal() {
    refused_as(
        "record Foe { name: text, hp: u8 }
var foes: Foe[2]
var pos: u8 = 0
scene S {
  let c = await menu targets foes start pos
  loop { yield }
}
start S
",
        "a `menu targets` with a `start` or `disabled`",
    );
}

/// A stored text in a declared font ends in a remap of every glyph it can
/// show (Errata 400). A template's text hole copies another text's glyphs
/// (game-font numbers), so a stored template holding one shown in a
/// declared font is covered by the same remap: its own descriptor's
/// literal runs are in the game font, and the hole's glyphs are the other
/// text's, whose descriptor holds them.
#[test]
fn a_stored_template_with_a_text_hole_in_a_declared_font_lowers() {
    lowers(
        "font talk fixed from \"assets/fonts/talk.yaff\"
var u: text = \"H\"
var t: text = \"GO\"
scene S {
  t = \"{u}I\"
  text t at (0, 0) on bg font talk
  text \"{u}I\" at (0, 2) on bg font talk
  loop { yield }
}
start S
",
    );
}
