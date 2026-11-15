//! Question 603 (a) (rulings ▸ Ninety-third round 1): a stored template's
//! `text` hole that names a local or a parameter takes the glyphs that text
//! shows at the store, its own holes read then, so a stored text holds at
//! most one level of template plus glyph runs; a store that would copy more
//! glyphs than the map has cells (1,024 on `dmg`) is the debug check
//! `text_too_long` (04 §7 ▸ A stored text in the interpreter).

use ldh_interp::TestOutcome;

use crate::waits::{outcomes, passes};

/// The one test of `src` and how it ended.
fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

/// Whether `o` stopped on the `text_too_long` debug check.
fn too_long(o: &TestOutcome) -> bool {
    matches!(o, TestOutcome::Stopped { error, .. }
        if error.debug_check().map(|c| c.name()) == Some("text_too_long"))
}

/// The ruling's helper: a parameter's text is copied as the glyphs it
/// shows when `greet` stores its template, so a later change to `hp`,
/// which the argument's own hole names, changes nothing shown.
#[test]
fn greet_copies_its_parameters_shown_glyphs() {
    passes(
        "var hp: u8 = 3
var t: text = \"\"
var u: text = \"\"
fn greet(name: text) -> text {
  return \"HI {name}\"
}
scene S {
  let s: text = \"HP {hp}\"
  t = greet(s)
  u = greet(\"BEN\")
  hp = 9
  text t at (0, 0)
  text u at (0, 1)
  wait 100
}
start S
test T \"greet\" in S {
  tick 2
  expect shown(\"HI HP 3\")
  expect shown(\"HI BEN\")
}
",
    );
}

/// `s = "{s}"` 2,300 times in one tick, `s` a local: each store copies
/// what `s` shows, so the text never nests and shows `a` (review rv115 F1
/// overflowed the stack on it).
#[test]
fn a_local_copied_into_itself_in_a_loop_does_not_nest() {
    passes(
        "var t: text = \"\"
scene S {
  var s: text = \"a\"
  repeat 100 {
    repeat 23 {
      s = \"{s}\"
    }
  }
  t = s
  text t at (0, 0)
  wait 100
}
start S
test T \"loop\" in S {
  tick 2
  expect shown(\"a\")
}
",
    );
}

/// Nine copies of a local into its own template grow by their glyphs, not
/// by a level each (the interim bound stopped a ninth level), and show
/// within the screen's 20 columns.
#[test]
fn nine_copies_into_a_bracketed_template_show() {
    passes(&format!(
        "var t: text = \"\"
scene S {{
  var s: text = \"a\"
  repeat 9 {{
    s = \"<{{s}}>\"
  }}
  t = s
  text t at (0, 0)
  wait 100
}}
start S
test T \"brackets\" in S {{
  tick 2
  expect shown(\"{}a{}\")
}}
",
        "<".repeat(9),
        ">".repeat(9)
    ));
}

// A copied text's own holes read at the store, a local's: template_snapshots.rs
// ▸ a_text_local_copies_the_glyphs_it_shows.

/// A local record's `text` field is part of the local, so it is copied as
/// glyphs too: nine stores of `m.name = "<{m.name}>"` do not nest, and a
/// field naming the top-level `hp` keeps the 1 it showed at the store.
#[test]
fn a_local_records_text_field_is_copied_as_glyphs() {
    passes(&format!(
        "record M {{ name: text }}
var hp: u8 = 1
var t: text = \"\"
var u: text = \"\"
scene S {{
  var m: M = M(name: \"a\")
  repeat 9 {{
    m.name = \"<{{m.name}}>\"
  }}
  t = m.name
  let n: M = M(name: \"HP {{hp}}\")
  u = \"[{{n.name}}]\"
  hp = 3
  text t at (0, 0)
  text u at (0, 1)
  wait 100
}}
start S
test T \"field\" in S {{
  tick 2
  expect shown(\"{}a{}\")
  expect shown(\"[HP 1]\")
}}
",
        "<".repeat(9),
        ">".repeat(9)
    ));
}

/// A local whose template names `g`, copied into `g`'s own template, is
/// `g`'s old glyphs, so `g` no longer reaches itself when shown.
#[test]
fn a_copy_into_the_place_it_names_does_not_show_itself() {
    passes(
        "var g: text = \"a\"
scene S {
  let s: text = \"{g}\"
  g = \"x{s}\"
  text g at (0, 0)
  wait 100
}
start S
test T \"no cycle\" in S {
  tick 2
  expect shown(\"xa\")
}
",
    );
}

/// `s = "{s}x"` from the empty text: the n-th store copies n - 1 glyphs,
/// so 1,025 stores copy at most 1,024, the map's cells.
fn grown(stores: u32) -> String {
    format!(
        "scene S {{
  var s: text = \"\"
  repeat {stores} {{
    s = \"{{s}}x\"
  }}
  wait 100
}}
start S
test T \"grown\" in S {{
  tick 2
}}
"
    )
}

/// Copying exactly the map's cells is within the limit.
#[test]
fn copying_the_maps_cells_is_within_the_limit() {
    assert_eq!(one(&grown(1025)), TestOutcome::Passed);
}

/// Copying one glyph more is the `text_too_long` debug check.
#[test]
fn copying_past_the_maps_cells_is_a_debug_check() {
    let o = one(&grown(1026));
    assert!(too_long(&o), "{o:?}");
}

/// A template of 16 copies of a local holds 16 times its glyphs: the
/// third store would hold 4,096 and stops.
#[test]
fn wide_copies_stop_past_the_maps_cells() {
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
    assert!(too_long(&o), "{o:?}");
}

/// The glyphs one store copies count together: two copies of a 600-glyph
/// local hold 1,200.
#[test]
fn two_copies_in_one_store_count_together() {
    let o = one("var t: text = \"\"
scene S {
  var s: text = \"\"
  repeat 600 {
    s = \"x{s}\"
  }
  t = \"{s}\"
  t = \"{s}{s}\"
  wait 100
}
start S
test T \"two\" in S {
  tick 2
}
");
    assert!(too_long(&o), "{o:?}");
}

/// A hole the renderer does not draw yet (an enum's name) inside a copied
/// text keeps its value, read at the store, and stops only where it is
/// drawn, which a run with no `display` passes over (draw.rs ▸
/// text_glyphs), as before the copy.
#[test]
fn an_undrawn_hole_inside_a_copy_is_kept_for_the_show() {
    passes(
        "enum Mood { calm, angry }
var mood: Mood = Mood.calm
var t: text = \"\"
scene S {
  var s: text = \"{mood}\"
  t = \"<{s}>\"
  text t at (0, 0)
  wait 100
}
start S
test T \"undrawn\" in S {
  tick 2
}
",
    );
}

/// A text inside a local union's payload is copied, so two copies of a
/// 600-glyph payload count 1,200.
#[test]
fn a_text_inside_a_local_union_is_copied() {
    let o = one(&format!(
        "union U {{ A(s: text), B }}
var t: text = \"\"
scene S {{
  var u: U = U.A(s: \"{}\")
  t = \"{{u}}{{u}}\"
  wait 100
}}
start S
test T \"union\" in S {{
  tick 2
}}
",
        "x".repeat(600)
    ));
    assert!(too_long(&o), "{o:?}");
}

/// A text inside a local ring (a parameter) is copied, so two copies of a
/// ring holding one 600-glyph text count 1,200.
#[test]
fn a_text_inside_a_local_ring_is_copied() {
    let o = one(&format!(
        "var t: text = \"\"
fn both(r: ring<text, 2>) -> text {{
  return \"{{r}}{{r}}\"
}}
scene S {{
  h: ring<text, 2>
  S.h.push(\"{}\")
  t = both(S.h)
  wait 100
}}
start S
test T \"ring\" in S {{
  tick 2
}}
",
        "x".repeat(600)
    ));
    assert!(too_long(&o), "{o:?}");
}

/// An element at a local index into a local array is what the hole shows,
/// copied alone: a later change to the array changes nothing shown.
#[test]
fn a_local_element_at_a_local_index_is_copied_alone() {
    passes(
        "var hp: u8 = 1
var t: text = \"\"
scene S {
  var xs: text[2] = [\"a\", \"HP {hp}\"]
  let i: u8 = 1
  t = \"<{xs[i]}>\"
  xs[1] = \"b\"
  hp = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"element\" in S {
  tick 2
  expect shown(\"<HP 1>\")
}
",
    );
}

/// An index read when shown (a top-level `var`) into a local array keeps
/// the whole local, copied at the store: the element it names when shown.
#[test]
fn a_live_index_into_a_local_array_keeps_the_whole_copy() {
    passes(
        "var j: u8 = 0
var t: text = \"\"
scene S {
  var xs: text[2] = [\"a\", \"b\"]
  t = \"<{xs[j]}>\"
  xs[1] = \"c\"
  j = 1
  text t at (0, 0)
  wait 100
}
start S
test T \"live index\" in S {
  tick 2
  expect shown(\"<b>\")
}
",
    );
}

/// A local index out of a local array's range reaches no value at the
/// store, so the store is the `bounds` debug check.
#[test]
fn a_local_index_out_of_range_stops_at_the_store() {
    let o = one("var t: text = \"\"
scene S {
  var xs: text[2] = [\"a\", \"b\"]
  var i: u8 = 5
  t = \"<{xs[i]}>\"
  wait 100
}
start S
test T \"bounds\" in S {
  tick 2
}
");
    assert!(
        matches!(&o, TestOutcome::Stopped { error, .. }
            if error.debug_check().map(|c| c.name()) == Some("bounds")),
        "{o:?}"
    );
}

/// A nested path into a local record is the part the hole shows, taken at
/// the store. (A `v2`'s component is a `px`, whose hole is not drawn yet.)
#[test]
fn a_nested_path_from_a_local_shows_its_part() {
    passes(
        "record In { n: u8, s: text }
record Out { a: In, b: text }
var t: text = \"\"
scene S {
  var o: Out = Out(a: In(n: 9, s: \"q\"), b: \"r\")
  t = \"{o.a.n}/{o.a.s}\"
  o.a.n = 1
  text t at (0, 0)
  wait 100
}
start S
test T \"nested\" in S {
  tick 2
  expect shown(\"9/q\")
}
",
    );
}
