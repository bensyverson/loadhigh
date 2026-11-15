//! Review rv110's probes of commit 473bbe35 (stored text, menu targets,
//! `for (i, x)`, any/all). The F1 and F2 probes assert the fixed behavior;
//! the rest print what they saw, see the report.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::support::{input, parse_clean, run_shaped};
use crate::waits::outcomes;

/// Asserts running `src` for `ticks` ticks, its records carrying `display`
/// (so a text the interpreter cannot show stops it, draw.rs ▸
/// text_glyphs), stops for a stored template whose local or parameter
/// ended (text.rs ▸ LOCAL_ENDED).
fn assert_local_ended(src: &str, ticks: u32) {
    let src = format!("game G {{ target: dmg, edition: 1 }}\n{src}");
    let files = parse_clean("t.ldh", &src);
    let shape = ldh_interp::TraceShape {
        display: true,
        ..Default::default()
    };
    match run_shaped(&files, &input(ticks, &[]), shape) {
        Err(RunError::Unsupported(u)) => assert!(u.what.contains("ended"), "{}", u.what),
        other => panic!("expected the ended-local stop, got {other:?}"),
    }
}

/// Asserts `o` is the stale-reference stop (DeadActor).
fn assert_dead_actor(o: &TestOutcome) {
    match o {
        TestOutcome::Stopped {
            error:
                RunError::Debug {
                    check: DebugCheck::DeadActor,
                    ..
                },
            ..
        } => {}
        other => panic!("expected DeadActor, got {other:?}"),
    }
}

fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.remove(0).1
}

/// F1: a fn returns a template naming its parameter; the caller passes it
/// to a proc whose own first parameter lands in the same env slot with the
/// same key (`Param(0)`). The fn's `x` ended, so showing it stops rather
/// than show the proc's `y`.
#[test]
fn param_slot_reuse_stops_as_ended() {
    assert_local_ended(
        "fn f(x: u8) -> text { return \"{x}\" }
proc show(y: u8, t: text) { text t at (0, 0) }
scene S {
  show(9, f(3))
  wait 100
}
start S
",
        2,
    );
}

/// F1 with a local: the fn's local and the caller's next local share key
/// Local(0) and the env slot; the fn's `x` ended, so showing it stops
/// rather than read the caller's later local.
#[test]
fn local_slot_reuse_stops_as_ended() {
    assert_local_ended(
        "fn f() -> text {
  let x: u8 = 3
  return \"{x}\"
}
var t: text = \"\"
scene S {
  t = f()
  let k: u8 = 9
  text t at (0, 0)
  wait 100
}
start S
",
        2,
    );
}

/// F2: a stored template naming an actor's field, shown after the actor is
/// killed and its pool slot reused by a new member, stops as every stale
/// reference does, rather than read the new member's field.
#[test]
fn actor_field_hole_after_slot_reuse() {
    let o = one("actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[1]
var t: text = \"\"
scene S {
  spawn Rock(id: 7) in rocks
  yield
  if let r = rocks[0] {
    t = \"{r.id}\"
    kill r
  }
  yield
  spawn Rock(id: 5) in rocks
  yield
  text t at (0, 0)
  wait 100
}
start S
test T \"reuse\" in S {
  tick 4
  expect shown(\"5\")
}
");
    assert_dead_actor(&o);
}

/// F1's text-valued variant: the proc's own `text` parameter lands in the
/// fn's ended parameter's slot, so reading the hole reached the proc's `t`
/// itself and stopped as a text that shows itself; it is the ended-local
/// stop.
#[test]
fn text_param_slot_reuse_stops_as_ended() {
    assert_local_ended(
        "fn f(x: u8) -> text { return \"{x}\" }
proc draw(t: text) { text t at (0, 0) }
scene S {
  draw(f(3))
  wait 100
}
start S
",
        2,
    );
}

/// F1 through an actor's trail: a template naming an actor's local,
/// stored in a `var`, shown by a new member of the same pool slot running
/// the same script with the same local at the same index, stops: the first
/// member's local ended with it.
#[test]
fn actor_trail_local_after_slot_reuse_stops_as_ended() {
    assert_local_ended(
        "actor Rock 8x8 {
  id: u8 = 0
  let x: u8 = id
  if id == 7 { t = \"{x}\" } else { text t at (0, 0) }
  loop { yield }
}
pool rocks: Rock[1]
var t: text = \"\"
scene S {
  spawn Rock(id: 7) in rocks
  yield
  yield
  if let r = rocks[0] { kill r }
  yield
  spawn Rock(id: 5) in rocks
  wait 100
}
start S
",
        8,
    );
}

/// F1 through a loop: a template naming a local of a loop's body, shown in
/// a later turn after the same `let` bound the local again, stops: the
/// turn it was stored in ended.
#[test]
fn loop_local_rebound_in_a_later_turn_stops_as_ended() {
    assert_local_ended(
        "var t: text = \"\"
scene S {
  for i in 0..2 {
    let x: u8 = i + 5
    if i == 0 { t = \"{x}\" } else { text t at (0, 0) }
  }
  wait 100
}
start S
",
        2,
    );
}

/// F2 for the owner's own field: a template naming the actor's own field,
/// stored in a `var`, shown by the scene after the actor's slot was
/// reused, stops as a stale reference.
#[test]
fn own_field_hole_after_slot_reuse() {
    let o = one("actor Rock 8x8 {
  id: u8 = 0
  if id == 7 { t = \"{id}\" }
  loop { yield }
}
pool rocks: Rock[1]
var t: text = \"\"
scene S {
  spawn Rock(id: 7) in rocks
  yield
  yield
  if let r = rocks[0] { kill r }
  yield
  spawn Rock(id: 5) in rocks
  yield
  text t at (0, 0)
  wait 100
}
start S
test T \"reuse\" in S {
  tick 6
  expect shown(\"5\")
}
");
    assert_dead_actor(&o);
}

/// A stored template naming a live actor's field reads it when shown, a
/// change after the store included.
#[test]
fn actor_field_hole_reads_the_live_actor_when_shown() {
    let o = one("actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[1]
var t: text = \"\"
scene S {
  spawn Rock(id: 7) in rocks
  yield
  if let r = rocks[0] {
    t = \"{r.id}\"
    r.id = 8
  }
  text t at (0, 0)
  wait 100
}
start S
test T \"live\" in S {
  tick 3
  expect shown(\"8\")
}
");
    assert_eq!(o, TestOutcome::Passed);
}

/// A chain of 1000 texts each showing the one before: deep nesting must
/// stop cleanly or show, never overflow the stack (it stops with Limit Depth; 693 shows).
#[test]
fn deep_chain_of_texts_does_not_overflow() {
    let o = one("var ts: text[1000]
scene S {
  ts[0] = \"x\"
  for i in 1..1000 {
    let j = i - 1
    ts[i] = \"{ts[j]}\"
  }
  text ts[999] at (0, 0)
  wait 100
}
start S
test T \"deep\" in S {
  tick 2
  expect shown(\"x\")
}
");
    eprintln!("deep_chain: {o:?}");
}

/// `{n:+}` of zero and of the extremes.
#[test]
fn plus_format_edges() {
    let o = one("var z: u8 = 0
var m: u16 = 65535
var lo: i8 = -128
scene S {
  text \"[{z:+}][{m:+}]\" at (0, 0)
  text \"[{lo:+}][{lo:05}][{m:3}]\" at (0, 1)
  wait 100
}
start S
test T \"edges\" in S {
  tick 2
  expect shown(\"[+0][+65535]\")
  expect shown(\"[-128][-0128][65535]\")
}
");
    eprintln!("plus_format_edges: {o:?}");
    assert_eq!(o, TestOutcome::Passed);
}

/// `for (i, x)` over an array whose body changes the array: `x` is the
/// element as the loop started (a snapshot) or as it is now?
#[test]
fn pair_for_body_mutates_array() {
    let o = one("var a: u8[3] = [1, 2, 3]
var s: u8 = 0
scene S {
  for (i, x) in a {
    if i == 0 { a[2] = 9 }
    s = s + x
  }
  wait 100
}
start S
test T \"snap\" in S {
  tick 1
  expect s == 6
}
");
    eprintln!("pair_for_body_mutates_array: {o:?}");
}

/// any/all with `it` nested: the inner any's `it` shadows the outer's.
#[test]
fn nested_any_all() {
    let o = one("var a: u8[3] = [1, 2, 3]
var b: u8[2] = [3, 4]
var r: bool = false
var q: bool = true
scene S {
  r = any(a, it == 3)
  q = all(a, it < 3)
  wait 100
}
start S
test T \"nested\" in S {
  tick 1
  expect r == true
  expect q == false
}
");
    eprintln!("nested_any_all: {o:?}");
}

/// menu targets with start past the last living entry.
#[test]
fn targets_start_past_last_living() {
    let o = one("record F { name: text, hp: u8 }
var foes: F[3]
var got: u8 = 99
scene S {
  messages rows 4 at row 14
  foes[0] = F(name: \"A\", hp: 1)
  foes[1] = F(name: \"B\", hp: 1)
  foes[2] = F(name: \"C\", hp: 0)
  let c = await menu targets foes start 2
  if let .Pick(i) = c { got = i }
  wait 100
}
start S
test T \"start\" in S {
  tick 3
  press a
  tick 2
  expect got == 0
}
");
    eprintln!("targets_start_past_last_living: {o:?}");
}

/// SUSPECTED: a stored template's hole indexing a table by a `var` (03 ▸
/// Templates requires "a table cell with an address for its index"): the
/// interpreter reads the cell when the template is stored, so a later
/// change of the index var is not seen when shown. Passing shows the
/// stored-time value (HERO 30), not the show-time one (MAGE 20).
#[test]
fn table_cell_hole_index_read_when_stored() {
    let o = one("record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: \"HERO\" 30
  B: \"MAGE\" 20
}
var r: cs.Row = cs.A
var t: text = \"\"
scene S {
  t = \"{cs[r].hp}\"
  r = cs.B
  text t at (0, 0)
  wait 100
}
start S
test T \"index\" in S {
  tick 2
  expect shown(\"30\")
}
");
    eprintln!("table_cell_hole_index_read_when_stored: {o:?}");
}

/// The same for an array element: `xs[i]` keeps the element `i` named when
/// stored.
#[test]
fn array_element_hole_index_read_when_stored() {
    let o = one("var xs: u8[2] = [5, 6]
var i: u8 = 0
var t: text = \"\"
scene S {
  t = \"{xs[i]}\"
  i = 1
  text t at (0, 0)
  wait 100
}
start S
test T \"index\" in S {
  tick 2
  expect shown(\"5\")
}
");
    eprintln!("array_element_hole_index_read_when_stored: {o:?}");
}
