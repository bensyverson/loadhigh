//! Leaf phzzlw: the music app plays at its tempo on the ROM. The step clock
//! counts ticks (std.sequencer `step`), so the band keeps 120 bpm, 7.465
//! frames a step, only while every tick fits the 17,556 M-cycle frame and
//! the ROM runs one tick a frame. The app's drawing is spread so that a tick
//! it plays untouched draws a few cells (music_app/draw.ldh), which this
//! file holds the ROM to: from frame 120, with the app's default song and no
//! key pressed, no frame lags and the ticks word advances once a frame.
//! (A song with notes in it costs the sequencer more than a frame on a tick
//! that starts three notes, drawing or no drawing; that is the step clock's
//! to fix, project/2026-11-26-music-tick-cost.md.) Pre-release: it builds the
//! app and runs 420 frames through gbcli, and a time bound fails by chance
//! on a busy machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::rv102_probes::gbcli;

const APP: &str = "../ldh-interp/tests/it/music_app";

/// The frames the run settles in (the startup draws and loads, and the
/// first steps), and the frames then measured.
const SETTLE: u32 = 120;
const MEASURED: u32 = 300;

/// A folder of its own for the build and the session.
fn work(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("music_ticks")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    d
}

/// gbcli's `result` for one `run` in `dir`'s session `session`.
fn run(bin: &Path, dir: &Path, session: &str, args: &[&str]) -> Value {
    let out = Command::new(bin)
        .arg("run")
        .args(args)
        .args([
            "--dir",
            &dir.display().to_string(),
            "--session",
            session,
            "--json",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = text.lines().next().unwrap_or_default();
    let v: Value = serde_json::from_str(line)
        .unwrap_or_else(|e| panic!("{e}: {text}{}", String::from_utf8_lossy(&out.stderr)));
    v["result"].clone()
}

/// The address the layout map gives a top-level field.
fn address(rom: &Path, name: &str) -> u16 {
    let text = std::fs::read_to_string(rom.with_extension("layout.json")).unwrap();
    let layout: Value = serde_json::from_str(&text).unwrap();
    let at = layout[name]["address"].as_str().unwrap();
    u16::from_str_radix(at.trim_start_matches('$'), 16).unwrap()
}

#[test]
#[ignore = "pre-release timing: builds the music app and runs 420 frames of gbcli"]
fn prerelease_timing_the_music_app_plays_untouched_a_tick_every_frame() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("untouched");
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join(APP);
    let rom = dir.join("music.gb");
    let built = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", &game.display().to_string(), "--out"])
        .arg(&rom)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    let ticks = format!("u16[0x{:X}]", address(&rom, "ticks"));
    let name = rom.display().to_string();
    let settled = run(
        &bin,
        &dir,
        "m",
        &[&name, "--frames", &SETTLE.to_string(), "--read", &ticks],
    );
    let before = settled["reads"][0]["value"].as_u64().unwrap();
    let measured = run(
        &bin,
        &dir,
        "m",
        &[
            "--frames",
            &MEASURED.to_string(),
            "--frame-budget",
            "--read",
            &ticks,
        ],
    );
    let after = measured["reads"][0]["value"].as_u64().unwrap();
    let frames = measured["frame_budget"]["frames"].as_array().unwrap();
    let lagging = frames
        .iter()
        .filter(|f| f["lag"] == true && f["lcd_off"] == false)
        .count();
    assert_eq!(lagging, 0, "frames in which the CPU never halted");
    assert_eq!(
        after - before,
        u64::from(MEASURED),
        "ticks run in {MEASURED} frames: the band's step is the sequencer's 7.465 ticks only at a tick a frame"
    );
}
