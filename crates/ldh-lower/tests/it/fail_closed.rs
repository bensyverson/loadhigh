//! Leaf wSNmon: a construct the interpreter runs and the backend does not
//! build is refused by name at its line, never lowered as something
//! else. A `saved` var lowered as an ordinary one would start fresh on
//! the ROM where the interpreter's `restore` brings it back.

use ldh_lower::LowerError;

use crate::support::lower_text;

const SAVED: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var hi: u8 = 0
var best: u8 = 0 saved
scene S {
  every frame { hi +%= 1 }
  loop { yield }
}
start S
";

#[test]
fn a_saved_var_is_refused_by_name_at_its_line() {
    match lower_text("saved", SAVED) {
        Err(LowerError::Unsupported { what, at }) => {
            assert_eq!(what, "a `saved` var (05 ▸ Save/SRAM)");
            assert_eq!(at, "saved.ldh:3");
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// The refusal is the var's, wherever it sits among the globals: one
/// declared after the scene is found too.
#[test]
fn a_saved_var_declared_last_is_refused() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
scene S {
  loop { yield }
}
start S
var best: u16 = 0 saved
";
    match lower_text("late", text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert!(what.contains("`saved` var"), "{what}");
            assert_eq!(at, "late.ldh:6");
        }
        other => panic!("not refused: {other:?}"),
    }
}
