//! A `Dir` held in a temporary (leaf 8jXhZR): a `Dir` is one byte, its
//! member's index, as an enum's is (composite.rs), so a `let` of one, an
//! `if` choosing one and a comparison of two hold it in a temporary.
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

const TEMPS: &str = r#"game DirTemps { target: dmg, edition: 1 }
var t: u8 = 0
var facing: Dir = .left
var same: u8 = 0
var turns: u8 = 0
scene S {
  every frame {
    t += 1
    let d: Dir = if t % 3 == 0 { .up } else { facing }
    if d == Dir.up { same += 1 }
    if d != facing {
      facing = d
      turns += 1
    } else {
      facing = if t % 2 == 0 { .right } else { .down }
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_dirs_held_in_temporaries_agree() {
    must_agree("dir-temps", TEMPS, &ticks(20));
}

/// A `Dir` from a temporary as a unit vector beside a position (04 ▸ 6).
const STEPS: &str = r#"game DirSteps { target: dmg, edition: 1 }
var t: u8 = 0
actor A 8x8 {
  loop {
    let d: Dir = if t % 2 == 0 { .right } else { .down }
    pos = pos + d
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn A(pos: (10, 20))
  loop { yield }
}
start S
"#;

#[test]
fn a_dir_from_a_temporary_steps_a_position() {
    must_agree("dir-steps", STEPS, &ticks(12));
}
