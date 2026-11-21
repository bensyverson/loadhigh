//! Leaf jhPZgQ (2): a dialog's choice and a menu's items picked at the
//! `await` by an index (04 Revision 1132): each text that is no
//! literal is an element of a constant array of literal texts (a top-level
//! `let`'s, a table's column, a field of a `let` array of records) at one
//! index, as the Japanese reference game's language setting picks them
//! (rulings ▸ Hundred-twenty-second round 1). The ROM lays each value's
//! dialog or menu out at compile time and picks one at the `await`, where
//! the interpreter reads the texts. Names carry the `pk71-` prefix:
//! must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

/// A press every `GAP` ticks: through the dialog and the menu twice,
/// moving the cursors and backing out of the last menu.
const GAP: u32 = 8;
const KEYS: [&[&str]; 10] = [
    &["a"],
    &["a"],
    &["down"],
    &["a"],
    &["right"],
    &["a"],
    &["down"],
    &["down"],
    &["a"],
    &["b"],
];

/// The language picks a dialog's text and its choice (a `let` array's
/// elements and a table's column) and a menu's items (a field of a `let`
/// array of records and a `let` array), each kept; a literal item beside
/// them; then the language changes and they are asked again.
const PICKS: &str = r#"game Pk71Picks { target: dmg, edition: 1 }
let ASK = ["SHALL WE GO?", "IKIMASHOU KA?"]
let YES = ["YES", "HAI"]
record Word { no: text }
table words: Word (no) {
  "NO"
  "IIE"
}
record Place { north: text, south: text }
let PLACES: Place[2] = [Place(north: "NORTH", south: "SOUTH"), Place(north: "KITA", south: "MINAMI")]
let EAST = ["EAST", "HIGASHI"]
var lang: u8 = 0
var picked: u8 = 0
var went: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await dialog ASK[lang] choice [YES[lang], words[lang].no, "OK"]
    match c {
      .Pick(i) => { picked = picked *% 4 +% i }
      .Back => { picked +%= 100 }
    }
    let m = await menu [PLACES[lang].north, PLACES[lang].south, EAST[lang]] wrap
    match m {
      .Pick(i) => { went = went *% 4 +% i }
      .Back => { went +%= 100 }
    }
    lang = (lang + 1) % 2
  }
}
start S
"#;

#[test]
fn a_dialog_and_a_menu_picked_by_the_language_agree() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(KEYS).collect();
    must_agree("pk71-picks", PICKS, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("pk71-picks-cells", PICKS, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
