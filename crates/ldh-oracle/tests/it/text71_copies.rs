//! Leaf jhPZgQ (3): a stored template copying a text local or parameter
//! (rulings ▸ Hundred-fifteenth round 1; 04 Revision 1133): the ROM copies
//! the glyphs the text shows when the template is stored, up to 128, as
//! the interpreter copies them (Revision 302), so a hole the copied text
//! reads when shown is read then, not later. Names carry the `cp71-`
//! prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// A local template whose own hole reads a `var` (copied as the glyphs it
/// shows when stored, so `n`'s later value never shows), a proc's text
/// parameter, a local holding a `let` array's element beside a copied
/// integer, and a copy of an empty text.
const COPIES: &str = r#"game Cp71Copies { target: dmg, edition: 1 }
let HELLO = ["HELLO", "KONNICHIWA"]
var said: text
var other: text
var both: text
var blank: text
var n: u8 = 3
var lang: u8 = 1
proc greet(name: text) {
  said = "HI {name}!"
}
scene S {
  let who = "ADA {n}"
  other = "[{who}]"
  greet("BOB")
  let w = HELLO[lang]
  let k: u8 = 42
  both = "{w}/{k}"
  let empty: text = ""
  blank = "<{empty}>"
  n = 7
  every frame {
    text said at (0, 1)
    text other at (0, 3)
    text both at (0, 5)
    text blank at (0, 7)
    text "N {n}" at (0, 9)
  }
}
start S
"#;

/// Two text copies in one template, and a third template holding both a
/// copy and a hole read when shown.
const TWO: &str = r#"game Cp71Two { target: dmg, edition: 1 }
var both: text
var mixed: text
var n: u8 = 3
scene S {
  let a = "ABCDEFGH {n}"
  let b = "IJKLMNOPQRST"
  both = "{a}+{b}"
  mixed = "{b} {n}"
  n = 9
  every frame {
    text both at (0, 1)
    text mixed at (0, 3)
  }
}
start S
"#;

#[test]
fn two_text_copies_in_one_template_agree() {
    must_agree("cp71-two", TWO, &ticks(4));
    if let Some(d) = cell_differences("cp71-twocells", TWO, 3) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_stored_template_copies_a_text_locals_glyphs_on_the_rom() {
    must_agree("cp71-copies", COPIES, &ticks(4));
    for n in [2, 3] {
        if let Some(d) = cell_differences("cp71-copycells", COPIES, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}
