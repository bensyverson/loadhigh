//! A stored template's snapshot holes and live holes (03 ▸ Templates;
//! rulings ▸ Ninety-second round 1 and 4, questions 597 (1) (b) and 602
//! (b)): a hole that names a local or a parameter, directly or as an
//! index, takes that value when the template is stored; a hole naming a
//! top-level `var`, an owner's field or a table cell stays a reference
//! read when the text is shown, and so does any index that is not a local
//! or a parameter.

use ldh_interp::TestOutcome;

use crate::waits::{outcomes, passes};

/// A formatting helper: a `fn` returns a template of its parameter, which
/// the caller stores and shows after the call has ended.
#[test]
fn a_fn_returning_a_template_of_its_parameter_shows_the_stored_value() {
    passes(
        "fn label(x: u8) -> text { return \"HP {x}\" }
var t: text = \"\"
scene S {
  t = label(3)
  text t at (0, 0)
  wait 100
}
start S
test T \"helper\" in S {
  tick 2
  expect shown(\"HP 3\")
}
",
    );
}

/// A local changed after the store does not change the text: the hole
/// took its value when stored.
#[test]
fn a_local_hole_is_a_snapshot() {
    passes(
        "scene S {
  var n: u8 = 1
  let t: text = \"N{n}\"
  n = 2
  text t at (0, 0)
  wait 100
}
start S
test T \"snapshot\" in S {
  tick 2
  expect shown(\"N1\")
}
",
    );
}

/// One template mixing a snapshot hole and a live one: the local keeps
/// its stored value, the top-level `var` is read when shown.
#[test]
fn a_template_mixes_a_snapshot_hole_and_a_live_one() {
    passes(
        "var hp: u8 = 1
scene S {
  var n: u8 = 5
  let t: text = \"{n}/{hp}\"
  n = 6
  hp = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"mixed\" in S {
  tick 2
  expect shown(\"5/7\")
}
",
    );
}

/// `\"HP {player.hp}\"` tracks the field: an owner's field is read when
/// shown, through a single actor and through the owner's own name.
#[test]
fn an_owner_field_hole_tracks_the_field() {
    passes(
        "actor Player 8x8 {
  hp: u8 = 3
  mine = \"[{hp}]\"
  loop { yield }
}
var t: text = \"\"
var mine: text = \"\"
scene S {
  spawn Player()
  yield
  yield
  t = \"HP {Player.hp}\"
  Player.hp = 9
  text t at (0, 0)
  text mine at (0, 1)
  wait 100
}
start S
test T \"field\" in S {
  tick 4
  expect shown(\"HP 9\")
  expect shown(\"[9]\")
}
",
    );
}

/// An index that is a local is copied when stored, while the array it
/// indexes, a top-level `var`, is still read when shown.
#[test]
fn a_local_index_is_copied_and_the_array_read_when_shown() {
    passes(
        "var xs: u8[2] = [5, 6]
var t: text = \"\"
scene S {
  var i: u8 = 0
  t = \"{xs[i]}\"
  i = 1
  xs[0] = 8
  text t at (0, 0)
  wait 100
}
start S
test T \"index\" in S {
  tick 2
  expect shown(\"8\")
}
",
    );
}

/// A parameter used as an index into a table is copied when stored: the
/// row it named is the one shown.
#[test]
fn a_parameter_index_into_a_table_is_copied() {
    passes(
        "record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: \"HERO\" 30
  B: \"MAGE\" 20
}
fn line(r: cs.Row) -> text { return \"{cs[r].name} {cs[r].hp}\" }
var t: text = \"\"
scene S {
  t = line(cs.B)
  text t at (0, 0)
  wait 100
}
start S
test T \"row\" in S {
  tick 2
  expect shown(\"MAGE 20\")
}
",
    );
}

/// A row-typed `var`'s field (`r.hp`) is a table cell indexed by the
/// `var`: the `var` is read when shown.
#[test]
fn a_row_var_field_reads_the_row_when_shown() {
    passes(
        "record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: \"HERO\" 30
  B: \"MAGE\" 20
}
var r: cs.Row = cs.A
var t: text = \"\"
scene S {
  t = \"{r.name} {r.hp}\"
  r = cs.B
  text t at (0, 0)
  wait 100
}
start S
test T \"row var\" in S {
  tick 2
  expect shown(\"MAGE 20\")
}
",
    );
}

/// An index whose own index is a top-level `var` is read when shown, a
/// level down too: `xs[ys[j]]` names the element `ys[j]` names then.
#[test]
fn a_nested_index_is_read_when_shown() {
    passes(
        "var xs: u8[3] = [5, 6, 7]
var ys: u8[2] = [0, 2]
var j: u8 = 0
var t: text = \"\"
scene S {
  t = \"{xs[ys[j]]}\"
  j = 1
  text t at (0, 0)
  wait 100
}
start S
test T \"nested index\" in S {
  tick 2
  expect shown(\"7\")
}
",
    );
}

/// An `inout` parameter is a parameter: its value is copied when stored,
/// so a later write through it is not seen.
#[test]
fn an_inout_parameter_hole_is_a_snapshot() {
    passes(
        "var hp: u8 = 2
var t: text = \"\"
proc label(inout n: u8) {
  t = \"<{n}>\"
  n = 4
}
scene S {
  label(&hp)
  text t at (0, 0)
  wait 100
}
start S
test T \"inout\" in S {
  tick 2
  expect shown(\"<2>\")
}
",
    );
}

/// A local of type `text` holding a stored template is copied as the
/// glyphs it shows at the store, its own holes read then: here a live
/// `var`, so the 3 written after the store is not shown. This expected
/// `[HP 3]`, 03 ▸ Templates' reading before question 603 (a) (rulings ▸
/// Ninety-third round 1), which copied the template with its holes live.
#[test]
fn a_text_local_copies_the_glyphs_it_shows() {
    passes(
        "var hp: u8 = 1
var t: text = \"\"
scene S {
  let s: text = \"HP {hp}\"
  t = \"[{s}]\"
  hp = 3
  text t at (0, 0)
  wait 100
}
start S
test T \"nested\" in S {
  tick 2
  expect shown(\"[HP 1]\")
}
",
    );
}

/// A template naming a task's local, stored in a top-level `var` and shown
/// by another trail after the task ended, shows the stored value.
#[test]
fn a_task_local_hole_shows_after_the_task_ended() {
    let o = outcomes(
        "var t: text = \"\"
task note(v: u8) {
  let w: u8 = v + 1
  t = \"{v}-{w}\"
  wait 1
}
scene S {
  await note(4)
  text t at (0, 0)
  wait 100
}
start S
test T \"task\" in S {
  tick 3
  expect shown(\"4-5\")
}
",
    );
    assert_eq!(o, [("T".to_owned(), TestOutcome::Passed)]);
}
