//! Review rv163's fixes on the ROM (leaf qAXgQS). F1: an `await fade`
//! writes its shift in every step, a long run a loop on a counter where a
//! waiting `repeat`'s is kept, so its palette follows the interpreter's
//! in a task's frame and when a `race` drops it part way. F2: a `text` on
//! the fixed layer from an actor, on a row its scene does not show, stops
//! the interpreter and is refused by the lowering by name.

use crate::cuts::{RBGP, lowered, register_trace};
use crate::rv163_probes::{interp_bgp, refused_before_both_sides};

fn bgp_agrees(name: &str, source: &str, ticks: u32) {
    let want = interp_bgp(source, ticks);
    let lir = lowered(name, source);
    let Some(bgp) = register_trace(name, &lir, RBGP, ticks + 1) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert_eq!(bgp[1..].to_vec(), want, "ROM {bgp:x?}");
}

/// A fade of N in a task, whose long runs loop on a counter in the
/// task's frame; the scene's own short fade runs beside it from tick W
/// and is overwritten in each tick after that the task's steps.
fn task_fade(n: u32, w: u32) -> String {
    format!(
        "game Rv163TaskFade {{ target: dmg, edition: 1 }}\nvar k: u8 = 0\ntask slow() {{\n  await fade out {n}\n}}\nactor Fader 8x8 {{\n  await slow()\n  loop {{ yield }}\n}}\nscene S {{\n  text \"HI\" at (1, 1)\n  spawn Fader(pos: (0, 0))\n  wait {w}\n  await fade in 3\n  loop {{\n    k +%= 1\n    yield\n  }}\n}}\nstart S\n"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fade_in_a_task_agrees_with_the_interpreter() {
    // Runs of 19, 20, 20 and 1: one-byte counters.
    bgp_agrees("rv163-taskfade", &task_fade(60, 20), 70);
}

#[test]
#[ignore = "pre-release: 790 ticks of gbcli requests, about 5 s"]
fn prerelease_a_long_fade_in_a_task_agrees_with_the_interpreter() {
    // Runs of 259 and 260: a two-byte counter.
    bgp_agrees("rv163-taskfade-long", &task_fade(780, 200), 790);
}

/// A fade in a `race` branch, dropped part way through a loop when the
/// other branch ends; a fade after it starts its loop again.
const RACE_FADE: &str = r#"game Rv163RaceFade { target: dmg, edition: 1 }
var k: u8 = 0
scene S {
  text "HI" at (1, 1)
  race {
    await fade out 30
  } with {
    wait 14
  }
  wait 3
  await fade out 12
  loop {
    k +%= 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fade_a_race_drops_agrees_with_the_interpreter() {
    bgp_agrees("rv163-racefade", RACE_FADE, 40);
}

/// An actor of a scene with a two-row box, its `text` on the fixed layer.
fn fixed_text(settings: &str, text: &str) -> String {
    format!(
        "game Rv163Text {{ target: dmg, edition: 1 }}\nvar step: u8 = 0\nactor Writer 8x8 {{\n  {text}\n  loop {{ yield }}\n}}\nscene S {{\n  {settings}\n  wait 1\n  spawn Writer(pos: (0, 0))\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fixed_text_above_the_box_from_an_actor_is_refused_before_both_sides() {
    refused_before_both_sides(
        "rv163-textabove",
        &fixed_text(
            "messages rows 2 at row 16",
            "text \"HI\" at (1, 15) on fixed",
        ),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_past_a_top_hud_from_an_actor_is_refused_before_both_sides() {
    refused_before_both_sides(
        "rv163-textpasthud",
        &fixed_text("hud top 2", "text \"HI\" at (1, 2)"),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_running_on_past_a_top_hud_from_an_actor_is_refused_before_both_sides() {
    refused_before_both_sides(
        "rv163-textrunon",
        &fixed_text("hud top 2", "text \"ABCD\" at (30, 1)"),
    );
}

/// Review rv163's unchecked case: a say typing at `speed max` (its share
/// of the tick's writes) while the camera pans a map wider than the
/// hardware's, so the streamer's columns take writes in the same ticks.
/// The record compares `step` (the tick the say ends, which its share
/// sets), `k` and the camera, not the cells drawn.
const SAY_STREAM: &str = r#"game Rv163SayStream { target: dmg, edition: 1 }
tiles t (empty, wall)
map wide cell 8 legend { '.': empty, '#': wall } """
########################################
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
#......................................#
########################################
"""
var step: u8 = 0
var k: u8 = 0
actor Teller 8x8 {
  await say "THE CAMERA PANS WHILE THIS TEXT TYPES ON AT FULL SPEED AND PAGES" speed max
  step = 1
  loop { yield }
}
scene S {
  map wide
  messages rows 2 at row 16
  spawn Teller(pos: (0, 0))
  loop {
    k +%= 1
    if k < 60 { camera.x += 2 }
    yield
  }
}
start S
"#;

#[test]
fn a_say_beside_the_camera_streamer_agrees_with_the_interpreter() {
    crate::rv114_probes::must_agree(
        "rv163-saystream",
        SAY_STREAM,
        r#"{"ticks": 90, "keys": [[40, ["a"]], [41, []], [70, ["a"]], [71, []]], "pokes": []}"#,
    );
}
