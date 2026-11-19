//! Leaf ueUfmv, the first two steps of project/2026-11-19-cut-on-the-rom.md:
//! 06 ▸ Interrupts step 2's register shadows as one block (shadows.asm),
//! which the camera's SCX and SCY moved into, present only in a program
//! that has a shadowed register; and 04 §7's Timer audio tick while the
//! LCD is off (TAC at 4,096 Hz, TMA = 188, `SoundStep` from the timer
//! until the next VBlank), present only in a program with sound. A
//! program with neither emits none of either, so its bytes are what
//! they were (the platformer's and Sokoban's ROMs are compared by `cmp`
//! in the leaf's report). The timer's steps are not in the trace: the
//! oracle sees only that a program with sound still agrees
//! (pong_tones.rs).

use crate::support::repo;

fn emitted(name: &str, source: &str) -> String {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        Box::leak(name.to_owned().into_boxed_str()),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    ldh_gb::emit(&lir).expect("emits")
}

const CAMERA: &str = r#"game Cam { target: dmg, edition: 1 }
var seen: px = 0
scene Room {
  loop {
    camera.x += 3
    seen = camera.x
    yield
  }
}
start Room
"#;

const PLAIN: &str = r#"game Plain { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  text "HI" at (1, 1)
  loop { n += 1
    yield }
}
start S
"#;

/// 01's Pong, whose tones reach std.sound.
fn pong01() -> String {
    std::fs::read_to_string(repo().join("spikes/s4/pong.ldh")).unwrap()
}

#[test]
fn a_camera_publishes_its_scroll_through_the_shadow_block() {
    let asm = emitted("cam.ldh", CAMERA);
    for want in [
        "SECTION \"shadows.asm",
        "DEF SHADOWS EQU 1",
        "ShadowsPublish:",
        "call ShadowsPublish",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
    assert!(
        !asm.contains("CameraScroll"),
        "the camera's own publish is gone"
    );
}

#[test]
fn a_program_with_no_shadowed_register_emits_no_shadow_block() {
    let asm = emitted("plain.ldh", PLAIN);
    for not in ["SECTION \"shadows.asm", "DEF SHADOWS", "ShadowsPublish:"] {
        assert!(!asm.contains(not), "`{not}` in a program with no shadow");
    }
}

#[test]
fn a_program_with_sound_paces_its_sound_by_the_timer_while_the_lcd_is_off() {
    let asm = emitted("pong01.ldh", &pong01());
    for want in [
        "DEF TIMER EQU 1",
        "SECTION \"timer.asm",
        "ROM0[$0050]",
        "jp TimerSound",
        "TimerSound:",
        "DEF rTAC EQU $FF07",
        "DEF TIMER_TMA EQU 188",
        "call TimerStart",
        "call nz, TimerStop",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
}

#[test]
fn a_program_with_no_sound_has_no_timer() {
    for (name, source) in [("plain.ldh", PLAIN), ("cam.ldh", CAMERA)] {
        let asm = emitted(name, source);
        // runtime.asm's own lines are behind `IF DEF(TIMER)`.
        for not in [
            "DEF TIMER",
            "SECTION \"timer.asm",
            "ROM0[$0050]",
            "TimerSound:",
        ] {
            assert!(!asm.contains(not), "`{not}` in {name}, which has no sound");
        }
    }
}
