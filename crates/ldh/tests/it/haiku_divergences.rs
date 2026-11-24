//! Two interpreter/ROM divergences the Haiku example builders met
//! (project/2026-11-24-{platformer,shmup}-haiku-dx-*.md), each a red probe
//! until fixed: `ldh test --on both` must report 0 diverged.
//!
//! 1. An actor with no script (only handlers) keeps animating on the ROM
//!    while a `cut` suspends it. 04 §7 ▸ Animation: "An actor frozen by
//!    `suspend` (§5) stops animating", and a cut is a suspend issuer. The
//!    interpreter freezes it; the ROM freezes only an actor whose `main`
//!    trail names a freezer (ldh-gb anims.rs reads that trail's
//!    `frozen_by`), so a kind with a script agrees (the control below).
//! 2. Text drawn by the scene a `cut fade 16 { goto S2 }` enters is
//!    `shown` six ticks later on the ROM than on the interpreter. A plain
//!    `goto` agrees (the control below).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// A `size 16 8` sheet of two 8x8 frames.
const FRAMES: &str = "format gbcli-pixels 1\nsize 16 8\ncolor 0 #ffffff\ncolor 1 #aaaaaa\n\
color 2 #555555\ncolor 3 #000000\nrows 0 0\n";

fn sheet() -> String {
    let rows: String = (0..8).map(|_| "3333333311111111\n").collect();
    format!("{FRAMES}{rows}")
}

/// Runs `source` (plus `w.pixels`) under `ldh test --on both`; returns
/// stdout and stderr together.
fn on_both(case: &str, source: &str) -> String {
    let bin = gbcli().expect("these probes need gbcli: set LDH_GBCLI");
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("haiku-divergences")
        .join(case);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".gbcli")).unwrap();
    fs::write(dir.join("w.pixels"), sheet()).unwrap();
    fs::write(dir.join("g.ldh"), source).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// The animation steps at ticks 9, 17 and 25; `over` lands at tick 22 and
/// the cut's fade freezes every other owner of the scene.
fn cut_game(script: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         sprite w 8x8 from \"w.pixels\" (a, b) {{\n  step: [a, b] every 8\n}}\n\
         var over: bool = false\n\
         actor H 8x8 sprite w {{\n  every frame {{\n    if !over {{ anim step }}\n  }}\n{script}}}\n\
         scene S {{\n  spawn H(pos: (40, 40))\n  wait until over\n  cut fade 16 {{ goto S2 }}\n}}\n\
         scene S2 {{\n  loop {{ yield }}\n}}\n\
         start S\n\
         test T1 \"the cut freezes the animation\" in S {{\n  tick 22\n  set over = true\n  tick 8\n  expect over\n}}\n"
    )
}

const AGREE: &str = "1 test on both: 1 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error";

#[test]
#[ignore = "red probe: the ROM keeps animating a script-less actor through a cut (interpreter frame 0, ROM frame 1 at tick 25)"]
fn a_cut_freezes_the_animation_of_an_actor_with_no_script() {
    let control = on_both("anim-script", &cut_game("  wait until over\n"));
    assert!(
        control.contains(AGREE),
        "control, an actor with a script:\n{control}"
    );
    let out = on_both("anim-handler-only", &cut_game(""));
    assert!(out.contains(AGREE), "handler-only actor:\n{out}");
}

/// `how` enters S2 from S; S2 draws a line on its first tick; the test
/// polls `shown` for 60 ticks after `over`.
fn shown_game(how: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         var over: bool = false\n\
         scene S {{\n  wait until over\n  {how}\n}}\n\
         scene S2 {{\n  clear(bg)\n  center(\"CLEAR\", 7)\n  loop {{ yield }}\n}}\n\
         start S\n\
         test T1 \"the line shows on both\" in S {{\n  tick 1\n  set over = true\n  tick 2\n  expect within 60: shown(\"CLEAR\")\n}}\n"
    )
}

#[test]
#[ignore = "red probe: after cut fade 16 { goto }, shown(t) is true at tick 19 on the interpreter and not before tick 25 on the ROM"]
fn text_drawn_after_a_cut_is_shown_on_the_same_tick_on_both() {
    let control = on_both("shown-goto", &shown_game("goto S2"));
    assert!(control.contains(AGREE), "control, a plain goto:\n{control}");
    let out = on_both("shown-cut", &shown_game("cut fade 16 { goto S2 }"));
    assert!(out.contains(AGREE), "cut fade 16:\n{out}");
}
