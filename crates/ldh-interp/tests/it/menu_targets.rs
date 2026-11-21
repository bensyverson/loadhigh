//! `await menu targets arr` (04 §9; question 596, leaf LWnTB7): the names
//! of `arr`'s entries whose `hp` is above 0, in index order, laid out and
//! answered as a menu of those names is (question 497), the down entries
//! left out; `.Pick(i)` gives `i`, the chosen entry's index in `arr`, and
//! `start` and `disabled` name `arr`'s indexes too. Found by the RPG
//! transcription (fixtures/parse/s4/rpg.ldh), whose FIGHT opens
//! `menu targets foes axis horizontal`.

use crate::waits::passes;

const FOES: &str = "\
record Foe { name: text, hp: u8 }
var foes: Foe[3]
var picked: u8 = 99
var backed: bool = false
scene B {
  messages rows 4 at row 14
  foes[0] = Foe(name: \"SLIME A\", hp: 0)
  foes[1] = Foe(name: \"BAT A\", hp: 9)
  foes[2] = Foe(name: \"GOLEM A\", hp: 30)
  let t = await menu targets foes axis horizontal
  match t {
    .Pick(i) => { picked = i }
    .Back => { backed = true }
  }
  wait 100
}
start B
";

/// The living foes' names, across, the down one left out; Right moves
/// the cursor and A picks `foes`' own index.
#[test]
fn a_targets_menu_shows_the_living_names_and_picks_the_arrays_index() {
    passes(&format!(
        "{FOES}
test T \"targets\" in B {{
  tick 1
  expect shown(\"▶BAT A  GOLEM A\")
  expect !shown(\"SLIME\")
  press right
  expect shown(\" BAT A ▶GOLEM A\")
  tick 1
  press a
  expect picked == 2
  expect !backed
}}
"
    ));
}

/// The first living entry starts under the cursor, and B backs out.
#[test]
fn a_targets_menu_starts_on_the_first_living_entry_and_b_backs_out() {
    passes(&format!(
        "{FOES}
test T \"first\" in B {{
  tick 1
  press a
  expect picked == 1
}}
test U \"back\" in B {{
  tick 1
  press b
  expect backed
  expect picked == 99
}}
"
    ));
}

/// `start` names `arr`'s index, and a stored template's name reads its
/// holes when the menu shows it.
#[test]
fn a_targets_menus_start_names_the_arrays_index() {
    passes(
        "record Foe { name: text, hp: u8 }
var foes: Foe[3]
var n: u8 = 4
var picked: u8 = 99
scene B {
  messages rows 4 at row 14
  foes[0] = Foe(name: \"A{n}\", hp: 1)
  foes[1] = Foe(name: \"B\", hp: 0)
  foes[2] = Foe(name: \"C\", hp: 1)
  n = 7
  let t = await menu targets foes start 2
  match t {
    .Pick(i) => { picked = i }
    .Back => {}
  }
  wait 100
}
start B
test T \"start\" in B {
  tick 1
  expect shown(\" A7\")
  expect shown(\"▶C\")
  press a
  expect picked == 2
}
",
    );
}
