//! A table cell's text shown with `say` (leaf whLWlE): a cell's string is
//! a stored template (rulings ▸ Eighty-eighth round 8, question 522 (a);
//! 03 ▸ Tables, Revision 196), so it shows as any stored template does,
//! a hole naming a top-level `var` read when the text is shown (03 ▸
//! Templates, question 602 (b)).

use crate::waits::passes;

/// A cell with no hole shows its glyphs, read through a row name and
/// through a subscript.
#[test]
fn say_shows_a_table_cells_text() {
    passes(
        "\
record Line { s: text }
table tc: Line (s) {
  A: \"HELLO\"
  B: \"BYE\"
}
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say tc.A.s speed max
  await say tc[1].s speed max
  done = 1
  wait 100
}
start S
test T \"cells\" in S {
  tick 1
  expect shown(\"HELLO\")
  press a
  expect shown(\"BYE\")
  expect !shown(\"HELLO\")
  tick 1
  press a
  expect done == 1
}
",
    );
}

/// A cell's holes are read when the text is shown: a top-level `var` (its
/// value then, not at the table's build), a `let`, an index by a `var`, a
/// format, a text, the current scene's field and another cell; and a
/// cell read in a template's hole shows the same.
#[test]
fn say_shows_a_table_cells_holes_read_when_shown() {
    passes(
        "\
record Line { s: text }
var hp: u8 = 7
let MAXHP: u8 = 99
var arr: u8[3] = [4, 5, 6]
var i: u8 = 1
var who: text = \"BOB\"
table tc: Line (s) {
  A: \"HP {hp}/{MAXHP}\"
  B: \"A{arr[i]} {who}!\"
  C: \"N{hp:03}\"
  D: \"{S.n} {tc.B.s}\"
}
scene S {
  n: u8 = 3
  messages rows 4 at row 14
  hp = 42
  i = 2
  await say tc.A.s speed max
  await say tc.B.s speed max
  await say tc.C.s speed max
  await say tc.D.s speed max
  await say \"<{tc.A.s}>\" speed max
  wait 100
}
start S
test T \"holes\" in S {
  tick 1
  expect shown(\"HP 42/99\")
  press a
  expect shown(\"A6 BOB!\")
  tick 1
  press a
  expect shown(\"N042\")
  tick 1
  press a
  expect shown(\"3 A6 BOB!\")
  tick 1
  press a
  expect shown(\"<HP 42/99>\")
}
",
    );
}
