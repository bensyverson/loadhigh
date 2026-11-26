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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_hud_and_its_fixed_text_agree_with_the_interpreter() {
    must_agree("hud", HUD, &ticks(80));
}

/// The platformer's screen: a `ram` map shown under a one-row HUD, the
/// fixed layer's text over the map's top row, `center` on the background
/// over the map's cells, and a `settile` beside them. The scene-start
/// picture lands before the first tick's text, as the interpreter's cut
/// draws it.
const OVER_MAP: &str = r#"game Hud { target: dmg, edition: 1 }
tiles t (empty, wall, coin)
tileprops t { solid: [wall] }
map level cell 8 ram legend { '.': empty, '#': wall, 'o': coin } """
#####
#.o.#
#...#
#####
"""
var lives: u8 = 3
proc draw_hud() { text "L{lives}" at (0, 0) on fixed }
scene Level {
  hud top 1
  map level
  draw_hud()
  center("HI", 2)
  wait 3
  settile(level, 2, 1, t.empty)
  lives -= 1
  draw_hud()
  wait 3
  center("BYE", 1)
  loop { yield }
}
start Level
"#;

#[test]
fn text_over_a_map_agrees_with_the_interpreter() {
    must_agree("hud-over-map", OVER_MAP, &ticks(20));
}
