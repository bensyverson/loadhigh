//! Review rv115's red probes: stored templates (rulings ▸ Ninety-second
//! round 1, 2, 4; 03 ▸ Templates, Revision 240), `any` and `all` over a
//! pool (03 ▸ Protocols 3; 04 §3 ▸ Kill during iteration).

use ldh_interp::TestOutcome;

use crate::waits::{outcomes, passes};

/// The one test of `src` and how it ended.
fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

/// `s = "{s}"`, `s` a local `text`, `n` × 23 times in one tick: each store
/// copies the local's template into the new one (Revision 240), so the
/// value nests `n * 23` deep; the test then shows it or not.
fn nested(n: u32, show: bool) -> String {
    format!(
        "var t: text = \"\"
scene S {{
  var s: text = \"a\"
  repeat {n} {{
    repeat 23 {{
      s = \"{{s}}\"
    }}
  }}
  t = s
  {}
  wait 100
}}
start S
test T \"deep\" in S {{
  tick 2
  expect shown(\"a\")
}}
",
        if show { "text t at (0, 0)" } else { "" }
    )
}

/// rv115 F1: a local `text` copied into its own template nests without
/// bound, and the clone or drop of a 2,300-deep text overflows the 2 MiB
/// test thread with no show at all: the process aborts (SIGABRT), so this
/// probe takes the whole binary down; run it alone. A checked program must
/// never abort the interpreter.
#[test]
#[ignore = "red probe: rv115 F1, aborts the test binary (stack overflow); run alone"]
fn rv115_f1_nested_text_copies_overflow_without_a_show() {
    let o = one(&nested(100, false));
    assert!(
        matches!(o, TestOutcome::Failed(_) | TestOutcome::Stopped { .. }),
        "{o:?}"
    );
}

/// rv115 F1 (b): shown, a 713-deep text overflows the stack before
/// render's depth guard (`FORM_WEIGHT` per level, text.rs ▸ show_hole)
/// stops it; on a 256 MiB thread the same run stops with `Limit Depth` at
/// the `text`. 690 levels show fine. Aborts the binary too.
#[test]
#[ignore = "red probe: rv115 F1, aborts the test binary (stack overflow); run alone"]
fn rv115_f1b_render_overflows_before_its_depth_guard() {
    let o = one(&nested(31, true));
    assert!(matches!(o, TestOutcome::Stopped { .. }), "{o:?}");
}

/// rv115 F2: an index that is a top-level `var` is read when shown (round
/// 4), but one of another array's `Index` type reaches hole_source wrapped
/// in the checker's `IndexInt` conversion (chains.rs ▸ index_value fits it
/// to an integer), which falls to `fixed` and is read at the store: the
/// text shows `1`, the element `i` named then, not `3`.
#[test]
#[ignore = "red probe: rv115 F2, a converted index hole is read when stored"]
fn rv115_f2_converted_index_is_read_when_shown() {
    let o = outcomes(
        "var xs: u8[4]
var i: xs.Index = 0
var t: text = \"\"
scene S {
  var ys: u8[4] = [1, 2, 3, 4]
  t = \"{ys[i]}\"
  i = 2
  text t at (0, 0)
  wait 100
}
start S
test T \"read when shown\" in S {
  tick 2
  expect shown(\"3\")
}
test U \"read when stored\" in S {
  tick 2
  expect shown(\"1\")
}
",
    );
    assert_eq!(o[0].1, TestOutcome::Passed, "{o:?}");
    assert_ne!(o[1].1, TestOutcome::Passed, "{o:?}");
}

/// rv115 F3: a member killed this tick reads as not alive and every walk
/// skips it (04 §3 ▸ Kill during iteration: "one 'killed this tick' rule
/// covers both"); `for` does (exec.rs ▸ for_step), but `any` and `all`
/// take sets.rs ▸ group_members, which filters only `live`, so the killed
/// member still counts: `any` is true, `all` false.
#[test]
#[ignore = "red probe: rv115 F3, any/all over a pool count a member killed this tick"]
fn rv115_f3_any_over_a_pool_skips_a_member_killed_this_tick() {
    passes(
        "actor B 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool bs: B[2]
var some: bool = true
var each: bool = false
var walked: u8 = 0
scene S {
  spawn B(hp: 5) in bs
  yield
  yield
  for x in bs { kill x }
  some = any(bs, it.hp > 0)
  each = all(bs, it.hp == 0)
  for x in bs { walked = walked + 1 }
  wait 100
}
start S
test T \"killed\" in S {
  tick 4
  expect walked == 0
  expect some == false
  expect each == true
}
",
    );
}

/// rv115 F4 (a): a text that shows itself stops the run (round 2, 04 ▸
/// A stored text in the interpreter), but SHOWS_ITSELF is an
/// `Unsupported`, which draw.rs ▸ text_glyphs drops when the run's record
/// has no `display`, as `ldh test`'s has not: the text is skipped, the run
/// goes on, and only an `expect shown` notices.
#[test]
#[ignore = "red probe: rv115 F4, the shows-itself stop is dropped in ldh test"]
fn rv115_f4a_two_texts_naming_each_other_stop_in_a_test() {
    let o = one("var a: text = \"\"
var b: text = \"\"
scene S {
  a = \"x{b}\"
  b = \"y{a}\"
  text a at (0, 0)
  wait 100
}
start S
test T \"cycle\" in S {
  tick 2
}
");
    assert!(matches!(o, TestOutcome::Stopped { .. }), "{o:?}");
}

/// rv115 F4 (b): the same for a stored scene field shown after its scene
/// ended (text.rs ▸ still_there's SCENE_GONE, an `Unsupported`).
#[test]
#[ignore = "red probe: rv115 F4, the scene-gone stop is dropped in ldh test"]
fn rv115_f4b_scene_field_hole_shown_in_another_scene_stops_in_a_test() {
    let o = one("var t: text = \"\"
scene A {
  score: u8 = 4
  t = \"S{score}\"
  goto B
}
scene B {
  text t at (0, 0)
  wait 100
}
start A
test T \"gone\" {
  tick 4
}
");
    assert!(matches!(o, TestOutcome::Stopped { .. }), "{o:?}");
}

/// rv115 F5 (a reading the design does not settle): `"{P.hp}"`, `P` a
/// single kind, fixes the single's reference when stored (text.rs ▸
/// hole_source: the kind's name is no place, so `fixed`), so after `P`
/// dies and is spawned again the show is the dead-actor check, though an
/// actor's field "keeps a reference to that source and reads it when
/// shown" (03 ▸ Templates) and `P.hp` anywhere else names the new single.
#[test]
#[ignore = "red probe: rv115 F5, a single kind's field hole is pinned to the actor at the store"]
fn rv115_f5_single_field_hole_after_respawn() {
    passes(
        "actor P 8x8 {
  hp: u8 = 1
  loop { yield }
}
var t: text = \"\"
scene S {
  spawn P(hp: 5)
  yield
  t = \"{P.hp}\"
  kill P
  yield
  spawn P(hp: 7)
  yield
  text t at (0, 0)
  wait 100
}
start S
test T \"single\" in S {
  tick 6
  expect shown(\"7\")
}
",
    );
}
