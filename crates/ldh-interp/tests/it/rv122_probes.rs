//! Review rv122's probes of 94602b00 (a local's text copied into a stored
//! template as the glyphs it shows, question 603 (a); review rv120 F1's
//! undrawn pieces).

use ldh_interp::{Limit, RunError, TestOutcome};

use crate::waits::{outcomes, passes};

fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

fn check_name(o: &TestOutcome) -> Option<&'static str> {
    match o {
        TestOutcome::Stopped { error, .. } => error.debug_check().map(|c| c.name()),
        _ => None,
    }
}

/// Runs `f` on a thread with the stack rv115_fixes' deep chain uses.
fn on_budget_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(1_768_000 + 64 * 1024)
            .spawn_scoped(s, f)
            .expect("thread")
            .join()
            .expect("run")
    })
}

/// A record local whose own `text` field holds a hole of the record's type
/// (which the renderer does not draw, so Copied keeps it as the value read
/// at the store): each `r.s = "{r}"` keeps the whole record, its text and
/// that text's kept record inside, so the stored text nests one level a
/// store, as `s = "{s}"` did before 603 (a). 2,000 stores: the nested
/// value's clone and drop recurse its depth and overflow the stack, or
/// take quadratic time. The rule (03 ▸ Templates, Revision 300): a stored
/// text holds at most one level of template.
#[test]
#[ignore = "rv122 red probe (F1): a hole the copy keeps (a record's) holds its text uncopied, so a stored text nests a level a store and its clone overflows the stack at 2,000 stores; aborts the binary"]
fn rv122_a_record_hole_kept_in_a_copy_nests_without_bound() {
    let src = "record R { s: text }
var t: text = \"\"
scene S {
  var r: R = R(s: \"a\")
  repeat 2 {
    repeat 1000 {
      r.s = \"{r}\"
    }
  }
  t = r.s
  wait 100
}
start S
test T \"nest\" in S {
  tick 2
}
";
    let o = on_budget_stack(|| one(src));
    assert_eq!(o, TestOutcome::Passed, "{o:?}");
}

/// The same through a union local with a `text` payload.
#[test]
#[ignore = "rv122 red probe (F1): a kept union hole nests a level a store and overflows the stack at 2,000 stores; aborts the binary"]
fn rv122_a_union_hole_kept_in_a_copy_nests_without_bound() {
    let src = "union U { A(s: text), B }
var t: text = \"\"
scene S {
  var u: U = U.A(s: \"a\")
  repeat 2 {
    repeat 1000 {
      u = U.A(s: \"{u}\")
    }
  }
  wait 100
}
start S
test T \"nest\" in S {
  tick 2
}
";
    let o = on_budget_stack(|| one(src));
    assert_eq!(o, TestOutcome::Passed, "{o:?}");
}

/// `{xs[i]}`, `xs` a local array of eight 200-glyph texts and `i` a local:
/// the hole shows one element, 200 glyphs, but the store copies the whole
/// array, 1,600 glyphs, past the map's cells: `text_too_long` on a text
/// that would show 200 glyphs.
#[test]
#[ignore = "rv122 red probe (F2): a local array's whole value is copied and counted for one element's hole, text_too_long at 1,600 glyphs for a 200-glyph text"]
fn rv122_an_element_hole_counts_only_the_element_it_shows() {
    let long = "x".repeat(200);
    let src = format!(
        "var t: text = \"\"
scene S {{
  let xs: text[8] = [\"{long}\", \"{long}\", \"{long}\", \"{long}\", \"{long}\", \"{long}\", \"{long}\", \"{long}\"]
  let i: u8 = 3
  t = \"{{xs[i]}}\"
  wait 100
}}
start S
test T \"elem\" in S {{
  tick 2
}}
"
    );
    let o = one(&src);
    assert_eq!(o, TestOutcome::Passed, "{o:?} ({:?})", check_name(&o));
}

/// `{m.name}`, `m` a local record whose other field names an actor that
/// is dead by the store: the hole shows only `name`, yet the store copies
/// `m.note` too and stops as dead_actor.
#[test]
#[ignore = "rv122 red probe (F2): a local record's unshown text field is rendered at the store, dead_actor for a hole that shows another field"]
fn rv122_a_field_hole_reads_only_the_field_it_shows() {
    let src = "record M { name: text, note: text }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[1]
var t: text = \"\"
scene S {
  spawn Rock(id: 7) in rocks
  yield
  var m = M(name: \"BEN\", note: \"\")
  if let r = rocks[0] {
    m.note = \"{r.id}\"
    kill r
  }
  yield
  t = \"{m.name}\"
  text t at (0, 0)
  wait 100
}
start S
test T \"field\" in S {
  tick 4
  expect shown(\"BEN\")
}
";
    let o = one(src);
    assert_eq!(o, TestOutcome::Passed, "{o:?} ({:?})", check_name(&o));
}

/// A 1,000-deep chain of stored texts in a top-level array, each naming
/// the one before, copied through a local: the copy renders through
/// Copied, whose frames depth.rs's TEXT_WEIGHT was not measured on. It
/// should stop at the depth guard (or copy), never overflow the budgeted
/// stack.
#[test]
fn rv122_copying_a_deep_chain_stays_within_the_stack() {
    let src = "var ts: text[1000]
var t: text = \"\"
scene S {
  ts[0] = \"x\"
  for i in 1..1000 {
    let j = i - 1
    ts[i] = \"{ts[j]}\"
  }
  let s = ts[999]
  t = \"{s}\"
  wait 100
}
start S
test T \"deep\" in S {
  tick 2
}
";
    let o = on_budget_stack(|| one(src));
    assert!(
        matches!(
            o,
            TestOutcome::Passed
                | TestOutcome::Stopped {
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

/// A local index into a top-level array of texts stays live in its base:
/// `{xs[i]}` shows the element as it is when shown.
#[test]
fn rv122_a_local_index_keeps_its_top_level_base_live() {
    passes(
        "var xs: text[2]
var hp: u8 = 1
var t: text = \"\"
scene S {
  xs[1] = \"HP {hp}\"
  let i: u8 = 1
  t = \"<{xs[i]}>\"
  hp = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"live\" in S {
  tick 2
  expect shown(\"<HP 7>\")
}
",
    );
}

/// An inout parameter's text is copied (03: an `inout` one included).
#[test]
fn rv122_an_inout_text_parameter_is_copied() {
    passes(
        "var hp: u8 = 1
var t: text = \"\"
var u: text = \"HP {hp}\"
proc grab(inout s: text) {
  t = \"<{s}>\"
}
scene S {
  grab(&u)
  hp = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"inout\" in S {
  tick 2
  expect shown(\"<HP 1>\")
}
",
    );
}

// A `?.` hole of type `text?` is D-OPTIONAL-RESULT, and `??` in a stored
// hole D-TEMPLATE-HOLE-NOT-ADDRESSABLE, so neither path reaches the copy.
