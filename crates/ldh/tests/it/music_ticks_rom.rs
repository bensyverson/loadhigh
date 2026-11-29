//! Leaf phzzlw: the music app plays at its tempo on the ROM. The step clock
//! counts ticks (std.sequencer `step`), so the band keeps 120 bpm, 7.465
//! frames a step, only while every tick fits the 17,556 M-cycle frame and
//! the ROM runs one tick a frame. The app's drawing is spread so that a tick
//! it plays untouched draws a few cells (music_app/draw.ldh), which this
//! file holds the ROM to: from frame 120, with the app's default song and no
//! key pressed, no frame lags and the ticks word advances once a frame.
//! Leaf nWdjSb: the same holds for a song with notes in it, where a tick
//! that starts notes (`sequencer.begin`, `strike`, `sing`) is the costliest
//! (project/2026-11-26-music-tick-cost.md): the app's default song is
//! rewritten to a note every 4, 8, 4 and 2 steps, and to a note every step,
//! in a copy of the app. The untouched song's is pre-release (it builds the
//! app and runs 420 frames through gbcli); the two with notes are red probes,
//! which note-start work alone has not brought under a frame.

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

/// A copy of the app in `dir` whose default song has row `r` playing a note
/// every `every[r]` steps, each as long as the gap (scripts/music_song.py
/// does the same rewrite; keep the two in step).
fn composed_app(dir: &Path, every: [u8; 4]) -> PathBuf {
    let app = dir.join("app");
    copy_tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join(APP), &app);
    let path = app.join("music.ldh");
    let text = std::fs::read_to_string(&path).unwrap();
    let anchor = "  for i in 0..4 { cast_in(i) }\n}\n";
    assert_eq!(text.matches(anchor).count(), 1, "defaults() changed shape");
    let list = every.map(|e| e.to_string()).join(", ");
    let song = format!(
        "  for i in 0..4 {{ cast_in(i) }}\n  for r in 0..4 {{\n    for k in 0..16 {{\n      if k % SONG_EVERY[r] == 0 {{\n        let n = if r == 3 {{ (k % 3) + 1 }} else {{ ((k * 3 + r) % 8) + 1 }}\n        piece.patterns[0].parts[r].steps[k] = sequencer.Step(note: n, len: SONG_EVERY[r])\n      }}\n    }}\n  }}\n}}\nlet SONG_EVERY: u8[4] = [{list}]\n"
    );
    std::fs::write(&path, text.replace(anchor, &song)).unwrap();
    app
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "mod.rs" {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

#[test]
#[ignore = "pre-release timing: builds the music app and runs 420 frames of gbcli"]
fn prerelease_timing_the_music_app_plays_untouched_a_tick_every_frame() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join(APP);
    a_tick_every_frame("untouched", &game);
}

#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since leaf l8a1Y8"]
fn prerelease_a_song_with_notes_plays_a_tick_every_frame() {
    let dir = work("sparse");
    let game = composed_app(&dir, [4, 8, 4, 2]);
    a_tick_every_frame("sparse", &game);
}

#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since leaf l8a1Y8"]
fn prerelease_a_note_on_every_step_plays_a_tick_every_frame() {
    let dir = work("dense");
    let game = composed_app(&dir, [1, 1, 1, 1]);
    a_tick_every_frame("dense", &game);
}

/// Leaf aa7qmm: eight notes a row (a note every two steps) and a pattern
/// turn. RIGHT while playing queues a pattern at the bar end; the press and
/// the turn must draw inside the frame the sequencer leaves, and the step
/// clock must keep a tick a frame. The pattern it turns to is untouched and
/// plays its source, so nothing in the band changed.
#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since leaf aa7qmm (6 lagging frames of 11 before)"]
fn prerelease_an_eight_note_song_turns_a_pattern_without_a_lag_frame() {
    let dir = work("eight-turn");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_tick_every_frame_with("eight-turn", &game, &["RIGHT@0", "-RIGHT@3"]);
}

/// Leaf aa7qmm: B held for 40 frames in the creature view over a song with
/// notes: it empties the step under the playhead and must do nothing on a
/// step that has none, drawing only the cells it changed, one tick's budget
/// at a time. The view is opened first so the hold is the clearing, not the
/// band view's sit-out.
#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since leaf aa7qmm (16 lagging frames of 80 before)"]
fn prerelease_an_eight_note_song_holds_b_without_a_lag_frame() {
    let dir = work("eight-hold");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_tick_every_frame_with("eight-hold", &game, &["A@0", "-A@2", "B@60", "-B@100"]);
}

/// Leaf aa7qmm: SELECT into the Chooser, whose own tileset streams behind
/// the change while its rows are painted: the paint spends the same playing
/// budget the band does. The change's remaining lag frames are the kernel's
/// seamless map draw (`SeamDraw` queues 18 rows, 10k M, in one tick), not
/// the app's drawing: this stays red until that is paced (leaf filed from
/// aa7qmm).
#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); red on the seamless map draw (2 lagging frames; 18 of 80 before aa7qmm)"]
fn prerelease_an_eight_note_song_changes_scene_without_a_lag_frame() {
    let dir = work("eight-scene");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_tick_every_frame_with("eight-scene", &game, &["SELECT@0", "-SELECT@3"]);
}

/// Builds `game` and holds the ROM to a tick a frame from frame `SETTLE`.
fn a_tick_every_frame(name: &str, game: &Path) {
    a_tick_every_frame_with(name, game, &[]);
}

/// Builds `game` and holds the ROM to a tick a frame from frame `SETTLE`,
/// with `keys` pressed on the measured run (`K@N -K@N`).
fn a_tick_every_frame_with(name: &str, game: &Path, keys: &[&str]) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // The composed apps' folders live in `work(name)`; the build and its
    // session go in a folder of their own beside it.
    let dir = work(&format!("{name}-rom"));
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
    let frames = MEASURED.to_string();
    let mut args: Vec<String> = vec![
        "--frames".into(),
        frames,
        "--frame-budget".into(),
        "--read".into(),
        ticks.clone(),
    ];
    if !keys.is_empty() {
        args.push("--keys".into());
        args.push(keys.join(" "));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let measured = run(&bin, &dir, "m", &args);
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
