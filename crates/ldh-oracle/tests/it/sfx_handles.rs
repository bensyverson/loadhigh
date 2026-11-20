//! Sound effects through a handle (leaf 8jXhZR; patterns.md Errata 224):
//! a `sfx` passed to a `proc` is its sound's number, one byte in the
//! callee's frame, and `play s` of a handle plays the sound the byte
//! names, tested against each of the program's sounds in turn. Built
//! through gbcli and compared with the interpreter tick by tick (the
//! trace holds std.sound's writes and state).

use crate::rv114_probes::{must_agree, ticks};

const HANDLES: &str = r#"game SfxHandles { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
sfx point: tone C5 to C6 for 6
var t: u8 = 0
proc sound(s: sfx) { play s }
proc twice(s: sfx, again: sfx) {
  sound(s)
  play again
}
scene S {
  every frame { t += 1 }
  wait 1
  sound(bloop)
  wait 5
  twice(point, blip)
  wait 8
  sound(if t % 2 == 0 { blip } else { bloop })
  loop { yield }
}
start S
"#;

#[test]
fn sounds_played_through_handles_agree() {
    must_agree("sfx-handles", HANDLES, &ticks(30));
}
