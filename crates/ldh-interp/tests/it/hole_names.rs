//! A hole of an enum, of `Dir` or of a table's row shows the name of its
//! member or row (03 ▸ Templates ▸ Formats: "`{e}` the name of an enum
//! value or table row"; leaf `A85Bqk`), wherever it is shown: a `say`, a `text` at
//! once, a stored template read when shown, a local copied into one when
//! stored, a table cell's text. A `bool`'s and a fixed-point value's are
//! value_holes.rs's (question 789). A hole of a row type whose table has a
//! row written with no name is the checker's D-HOLE-ROW-UNNAMED (question
//! 837 (c)), so no run meets one.

use crate::waits::passes;

#[test]
fn an_enum_hole_shows_its_members_name() {
    passes(
        "enum Mood { calm, angry }
var m: Mood = .angry
scene S {
  text \"[{m}]\" at (0, 0)
  wait 100
}
start S
test T \"enum\" in S {
  tick 2
  expect shown(\"[angry]\")
}
",
    );
}

#[test]
fn a_dir_hole_shows_its_members_name() {
    passes(
        "var d: Dir = .left
scene S {
  let e: Dir = .down
  text \"{d} {e} {Dir.up}\" at (0, 0)
  wait 100
}
start S
test T \"dir\" in S {
  tick 2
  expect shown(\"left down up\")
}
",
    );
}

#[test]
fn a_row_hole_shows_its_rows_name() {
    passes(
        "record G { hp: u8 }
table cs: G (hp) {
  SLIME: 3
  BAT: 4
}
var r: cs.Row = .BAT
scene S {
  text \"<{r}>{cs.SLIME}\" at (0, 0)
  wait 100
}
start S
test T \"row\" in S {
  tick 2
  expect shown(\"<BAT>SLIME\")
}
",
    );
}

/// A stored template keeps a `var`'s hole as its place, so it shows the
/// member the `var` holds when shown; a local's hole is copied when
/// stored, so it shows the member it held then.
#[test]
fn a_stored_template_shows_the_name_when_shown_or_when_copied() {
    passes(
        "enum Mood { calm, angry }
var m: Mood = .calm
var t: text = \"{m}\"
fn label(x: Mood) -> text {
  return \"<{x}>\"
}
var u: text
scene S {
  u = label(.angry)
  m = .angry
  text t at (0, 0)
  text u at (0, 1)
  wait 100
}
start S
test T \"stored\" in S {
  tick 2
  expect shown(\"angry\")
  expect shown(\"<angry>\")
}
",
    );
}

/// A `say`'s text, typed into the message box a letter at a time.
#[test]
fn a_says_enum_hole_shows_its_members_name() {
    passes(
        "enum Mood { calm, angry }
var m: Mood = .angry
scene S {
  messages rows 4 at row 14
  await say \"I AM {m}\"
  wait 100
}
start S
test T \"say\" in S {
  tick 30
  expect shown(\"I AM angry\")
}
",
    );
}

/// A table's text cell whose template names an enum `var`, read when the
/// cell is shown.
#[test]
fn a_table_cells_text_shows_an_enum_holes_name() {
    passes(
        "enum Mood { calm, angry }
var m: Mood = .calm
record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: \"FOE {m}\" 1
}
scene S {
  m = .angry
  text cs[cs.A].name at (0, 0)
  wait 100
}
start S
test T \"cell\" in S {
  tick 2
  expect shown(\"FOE angry\")
}
",
    );
}

// A hole of a table's row type, where the table has a row written with no
// name, is refused by the checker (D-HOLE-ROW-UNNAMED, question 837 (c)):
// no run meets it (ldh-check tests/it/hole_row_unnamed.rs).
