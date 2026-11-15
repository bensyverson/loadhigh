//! Review rv115's fixes past its probes (rv115_probes.rs): the interim
//! bound on copied texts (question 603), render's depth guard, a converted
//! index kept live, `any` over a protocol after a kill, the ruled text stops
//! as debug checks, and the stops `ldh test` no longer drops.

use ldh_interp::{DebugCheck, Limit, RunError, TestOutcome};

use crate::waits::{outcomes, passes};

/// The one test of `src` and how it ended.
fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

/// Whether `o` stopped as unsupported, naming question 603.
fn stops_naming_603(o: &TestOutcome) -> bool {
    matches!(o, TestOutcome::Stopped { error: RunError::Unsupported(u), .. } if u.what.contains("603"))
}

/// `s = "{s}"` run `n` times on a local `s` that starts `"a"`, then shown.
fn copies(n: u32) -> String {
    format!(
        "var t: text = \"\"
scene S {{
  var s: text = \"a\"
  repeat {n} {{
    s = \"<{{s}}>\"
  }}
  t = s
  text t at (0, 0)
  wait 100
}}
start S
test T \"copies\" in S {{
  tick 2
  expect shown(\"{}a{}\")
}}
",
        "<".repeat(n as usize),
        ">".repeat(n as usize)
    )
}

/// Eight copies of a local text into its own template nest and show.
#[test]
fn eight_nested_copies_show() {
    assert_eq!(one(&copies(8)), TestOutcome::Passed);
}

/// A ninth stops by name, unsupported until question 603 is ruled.
#[test]
fn a_ninth_nested_copy_stops_naming_question_603() {
    let o = one(&copies(9));
    assert!(stops_naming_603(&o), "{o:?}");
}

/// A template of 16 copies of a local text grows 16 times at each store;
/// it stops by name before it holds more parts than the bound, long before
/// eight levels (16^8 parts) would exhaust the host.
#[test]
fn wide_copies_stop_naming_question_603() {
    let holes = "{s}".repeat(16);
    let o = one(&format!(
        "scene S {{
  var s: text = \"a\"
  repeat 8 {{
    s = \"{holes}\"
  }}
  wait 100
}}
start S
test T \"wide\" in S {{
  tick 2
}}
"
    ));
    assert!(stops_naming_603(&o), "{o:?}");
}

/// A stored template made inside a `fn` shown at once is still stopped in
/// `ldh test`: only a hole the renderer cannot draw yet goes unqueued when
/// the run has no `display` (draw.rs ▸ text_glyphs).
#[test]
fn a_copy_stop_inside_a_shown_call_stops_a_test() {
    let o = one("fn deep() -> text {
  var s: text = \"a\"
  repeat 12 {
    s = \"{s}\"
  }
  return s
}
scene S {
  text deep() at (0, 0)
  wait 100
}
start S
test T \"inside\" in S {
  tick 2
}
");
    assert!(stops_naming_603(&o), "{o:?}");
}

/// A chain of 1000 texts in a top-level array, each naming the one before
/// (no copy), stops at render's depth guard within the stack the guard
/// budgets (depth.rs ▸ BUDGET_BYTES, 1,768,000 bytes, plus the tick's
/// frames): weighed as a cast (3 units a level) it took 2,915 bytes a
/// level and overflowed such a thread. Aborts the binary if it overflows.
#[test]
fn a_deep_text_chain_stops_at_the_guard_within_its_budget() {
    let src = "var ts: text[1000]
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
}
";
    let o = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(1_768_000 + 64 * 1024)
            .spawn_scoped(s, || one(src))
            .expect("thread")
            .join()
            .expect("run")
    });
    assert!(
        matches!(
            o,
            TestOutcome::Stopped {
                error: RunError::Limit {
                    limit: Limit::Depth,
                    ..
                },
                ..
            }
        ),
        "{o:?}"
    );
}

/// Another array's `Index`, a top-level `var`, into a scene's field array
/// is fitted to an integer (chains.rs ▸ index_value): the conversion keeps
/// the `var` live, read when shown (round 4).
#[test]
fn a_converted_index_into_a_field_array_is_read_when_shown() {
    passes(
        "var xs: u8[4]
var i: xs.Index = 0
var t: text = \"\"
scene S {
  ys: u8[4] = [1, 2, 3, 4]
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
",
    );
}

/// A local index converted is still copied when stored (round 1).
#[test]
fn a_converted_local_index_is_copied_when_stored() {
    passes(
        "var xs: u8[4]
var t: text = \"\"
scene S {
  var ys: u8[4] = [1, 2, 3, 4]
  var i: xs.Index = 0
  t = \"{ys[i]}\"
  i = 2
  text t at (0, 0)
  wait 100
}
start S
test T \"copied\" in S {
  tick 2
  expect shown(\"1\")
}
",
    );
}

/// `any` and `all` over a protocol skip a conformer killed this tick, as
/// `for` does (04 §3 ▸ Kill during iteration).
#[test]
fn any_over_a_protocol_skips_a_conformer_killed_this_tick() {
    passes(
        "protocol Hurt {
  hp: u8
}
actor B: Hurt 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool bs: B[2]
var some: bool = true
var each: bool = false
scene S {
  spawn B(hp: 5) in bs
  yield
  yield
  for x in bs { kill x }
  some = any(Hurt, it.hp > 0)
  each = all(Hurt, it.hp == 0)
  wait 100
}
start S
test T \"killed\" in S {
  tick 4
  expect some == false
  expect each == true
}
",
    );
}

/// The ruled text stops are debug checks, by name.
#[test]
fn the_ruled_text_stops_are_debug_checks() {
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
    assert!(
        matches!(&o, TestOutcome::Stopped { error, .. } if error.debug_check() == Some(&DebugCheck::TextShowsItself)),
        "{o:?}"
    );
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
    assert!(
        matches!(&o, TestOutcome::Stopped { error, .. } if error.debug_check() == Some(&DebugCheck::SceneNotCurrent)),
        "{o:?}"
    );
}

/// A single kind's field nested in a path (`P.r.n`) is read from the
/// single alive when shown too.
#[test]
fn a_single_field_path_hole_reads_the_new_single() {
    passes(
        "record R {
  n: u8
}
actor P 8x8 {
  r: R = R(n: 1)
  loop { yield }
}
var t: text = \"\"
scene S {
  spawn P(r: R(n: 3))
  yield
  t = \"{P.r.n}\"
  kill P
  yield
  spawn P(r: R(n: 9))
  yield
  text t at (0, 0)
  wait 100
}
start S
test T \"single\" in S {
  tick 6
  expect shown(\"9\")
}
",
    );
}
