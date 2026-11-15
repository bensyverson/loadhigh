//! Leaf nKrsTG: `anim` statements, stores to `anim` and phase 6's
//! animation step (04 §7 ▸ Animation; patterns.md Errata 22), as the
//! platformer's hero and walkers use them: a new animation restarts the
//! cycle, the one playing again changes nothing, `anim none` stops it, a
//! hidden actor's counter holds, and a suspension freezes it. Built
//! through gbcli and compared with the interpreter, `anim` traced as the
//! first frame + 1 and `frame` as the step shows it.

use crate::rv114_probes::{must_agree, ticks};

const ANIMS: &str = r#"game Anims { target: dmg, edition: 1 }
sprite hero 16x16 (idle, run1, run2, jump) {
  run: [run1, run2] every 3
  hop: [jump, idle, run2] every 2
}
var n: u8 = 0
actor Hero 16x16 sprite hero {
  every frame {
    n += 1
    if n == 10 { self.anim = hero.hop }
    if n == 14 { self.anim = hero.hop }
    if n == 20 { self.anim = hero.run }
    if n == 30 { visible = false }
    if n == 36 { visible = true }
    if n == 48 { frame = hero.jump }
  }
  anim run
  wait 40
  anim none
  wait 5
  anim run
}
scene S {
  spawn Hero()
  wait 52
  suspend others {
    wait 6
  }
  loop { yield }
}
start S
"#;

#[test]
fn animations_agree_with_the_interpreter() {
    must_agree("anims", ANIMS, &ticks(70));
}
