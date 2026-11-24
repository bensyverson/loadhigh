//! The suggestions of the diagnostics audit ▸ Part 1 §11, Assets, sprites
//! and sound: each is left by plain `ldh fix`, applied by `--all`, and the
//! game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn an_animation_with_no_rate_takes_every_8() {
    let src = "sprite runner 16x16 (a, b) {\n  go: [b, a]\n}\nscene Main { }\n";
    assert_eq!(
        suggested(Code::AnimNoEvery, src),
        "sprite runner 16x16 (a, b) {\n  go: [b, a] every 8\n}\nscene Main { }\n"
    );
}

const PULSE: &str = "  sound.pulse(.one, sound.Tone(), sound.pitch(36))\n  loop { yield }\n";

#[test]
fn the_one_scene_that_plays_declares_its_voices() {
    let src = format!("use std.sound\n\nscene Title {{\n{PULSE}}}\n");
    assert_eq!(
        suggested(Code::VoicesUndeclared, &src),
        format!("use std.sound\n\nscene Title {{\n  voices all\n{PULSE}}}\n")
    );
}

#[test]
fn two_scenes_leave_which_plays_to_the_author() {
    let src = format!(
        "use std.sound\n\nscene Title {{\n{PULSE}}}\nscene Other {{\n  loop {{ yield }}\n}}\nstart Title\n"
    );
    assert_eq!(suggestions_of(Code::VoicesUndeclared, &src), 0);
}
