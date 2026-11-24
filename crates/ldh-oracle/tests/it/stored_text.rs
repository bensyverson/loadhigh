//! Leaf lIr5KS: stored texts on the ROM (04 ▸ A stored text in the
//! interpreter; patterns.md Errata 212), built through gbcli and compared
//! with the interpreter, `display` included (the trace holds no text, so
//! the drawn cells are what agree). Names carry the `stxt-` prefix:
//! must_agree's work folder is shared by name across modules.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// The drawn cells agree with the interpreter's screen after `n` ticks.
fn cells_agree(name: &str, source: &str, n: u32) {
    if let Some(d) = cell_differences(name, source, n) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

/// A `say` of a stored text pages the text the place holds at the
/// `await`, a long one and a short one, and the empty text, as the
/// interpreter's does (patterns.md Errata 213).
const SAY: &str = r#"game StxtSay { target: dmg, edition: 1 }
var said: text = "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG, AND THEN IT RUNS ALL THE WAY HOME TO TELL ITS FRIENDS."
var other: text
var step: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await say said
  step = 1
  said = "FAST NOW."
  await say said speed max
  step = 2
  await say other
  step = 3
  loop { yield }
}
start S
"#;

fn say_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (20, &["a"]),
        (60, &["a"]),
        (62, &["a"]),
        (70, &["a"]),
        (90, &["a"]),
        (100, &["a"]),
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_of_a_stored_text_agrees() {
    must_agree(
        "stxt-say",
        SAY,
        &crate::text_waits::input(120, &say_presses()),
    );
    for n in [10, 40, 63, 75] {
        let Some(d) =
            crate::text_waits::box_differences("stxt-saycells", SAY, &say_presses(), n, 14)
        else {
            return;
        };
        assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
    }
}

/// A template stored from a proc's locals keeps their values when stored,
/// and its `var` hole is read when shown, ticks later.
#[test]
fn a_stored_template_copied_from_locals_shows_later() {
    must_agree("stxt-copied", COPIED, &ticks(12));
    cells_agree("stxt-copied", COPIED, 12);
}

/// Arrays of texts, a record holding a text, and holes of a text place,
/// an enum, a `bool` and a row, shown at once and stored.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_texts_in_arrays_records_and_named_holes_agree() {
    must_agree("stxt-places", PLACES, &ticks(8));
    cells_agree("stxt-places", PLACES, 8);
}

const COPIED: &str = r#"game StxtCopied { target: dmg, edition: 1 }
var msg: text = "READY"
var score: u8 = 7
proc note(hp: u8, big: u16) {
  let left: u8 = hp + 1
  msg = "HP{hp}/{left} {big:5} S{score}"
}
scene S {
  text msg at (1, 1)
  wait 2
  note(3, 1234)
  wait 2
  score = 42
  text msg at (1, 3)
  wait 2
  msg = "BYE NOW, SEE YOU"
  text msg at (1, 5)
  loop { yield }
}
start S
"#;

const PLACES: &str = r#"game StxtPlaces { target: dmg, edition: 1 }
enum Mood { calm, angry }
record Foe { hp: u8 }
table foes: Foe (hp) {
  SLIME: 3
  BAT: 7
}
record Npc { name: text, age: u8 }
var names: text[3] = ["ANN", "BO", "CY"]
var who: Npc = Npc(name: "DEE", age: 30)
var mood: Mood = .calm
var lit: bool = false
var r: foes.Row = foes.SLIME
var tag: text = "{who.name} IS {mood}"
var i: u8 = 0
scene S {
  text names[1] at (0, 0)
  text "{who.name} {who.age} {lit} {r}" at (0, 1)
  text tag at (0, 2)
  wait 2
  mood = .angry
  lit = true
  r = foes.BAT
  who.name = names[2]
  names[0] = "ZED{i}"
  text tag at (0, 3)
  text "{names[0]}/{lit}/{r}" at (0, 4)
  loop { yield }
}
start S
"#;
