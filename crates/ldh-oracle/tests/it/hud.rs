//! Leaf nKrsTG: a scene's `hud top N` and `text … on fixed` (patterns.md
//! Errata 21), the platformer's HUD: the fixed layer's text queued at the
//! window map's cells, charged as the interpreter charges it, through a
//! scene with no HUD and back. Built through gbcli and compared with the
//! interpreter, `display` included.

use crate::rv114_probes::{must_agree, ticks};

const HUD: &str = r#"game Hud { target: dmg, edition: 1 }
var lives: u8 = 3
var coins: u8 = 0
proc draw_hud() { text "L{lives} C{coins}/8" at (0, 0) on fixed }
scene Level {
  hud top 1
  n: u8 = 0
  draw_hud()
  loop {
    n += 1
    if n % 4 == 0 {
      coins += 1
      draw_hud()
    }
    if n == 30 { goto Away }
    yield
  }
}
scene Away {
  text "AWAY" at (2, 3)
  wait 5
  lives -= 1
  goto Level
}
start Level
"#;

#[test]
fn a_hud_and_its_fixed_text_agree_with_the_interpreter() {
    must_agree("hud", HUD, &ticks(80));
}
