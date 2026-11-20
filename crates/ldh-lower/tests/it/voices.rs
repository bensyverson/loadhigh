//! Leaf Sv57G6: a scene's `voices` in LIR (patterns.md Errata 108). A
//! program that reaches std.sound and has a scene that owns a voice
//! carries the scene-start stops, a routine that calls std.sound's
//! `stop`; the step's wave samples are built only where a scene owns the
//! wave, the only way a program reaches them.

use ldh_ir::lir;

use crate::support::lower_text;

fn program(voices: &str) -> String {
    format!(
        r"game V {{ target: dmg, edition: 1 }}
use std.sound
var n: u8 = 0
scene S {{
  {voices}
  every frame {{
    n +%= 1
    if n == 2 {{ sound.pulse(.one, sound.Tone(), 3000) }}
  }}
  loop {{ yield }}
}}
start S
"
    )
}

fn sound(p: &lir::Program) -> &lir::Sound {
    p.sound.as_ref().expect("the sound service")
}

#[test]
fn a_scene_that_owns_a_voice_carries_the_scene_start_stops() {
    let p = lower_text("v", &program("voices pulse1")).unwrap();
    let s = sound(&p);
    let r = s.voices.expect("the scene-start stops");
    assert_eq!(p.routines[r].name, "scene voices");
    let names: Vec<&str> = p.routines.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"sound.stop"), "{names:?}");
    assert!(!s.wave, "no scene owns the wave");
    assert!(s.effects.is_none(), "no inline tone");
}

#[test]
fn a_scene_that_owns_the_wave_has_the_step_load_its_samples() {
    for voices in ["voices all", "voices wave, noise"] {
        let p = lower_text("v", &program(voices)).unwrap();
        assert!(sound(&p).wave, "{voices}");
    }
}
