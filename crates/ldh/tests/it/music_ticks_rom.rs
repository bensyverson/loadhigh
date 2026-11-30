//! Leaf phzzlw: the music app plays at its tempo on the ROM. The step clock
//! counts ticks (std.sequencer `step`), so the band keeps 120 bpm, 7.465
//! frames a step, only while every tick fits the 17,556 M-cycle frame and
//! the ROM runs one tick a frame. The app's drawing is spread so that a tick
//! it plays untouched draws a few cells (fixtures/band/draw.ldh), which this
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

const APP: &str = "../../fixtures/band";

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
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli"]
fn prerelease_the_music_app_plays_untouched_a_tick_every_frame() {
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
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since 2026-11-29 (the hold waits out the tick that starts a note)"]
fn prerelease_an_eight_note_song_holds_b_without_a_lag_frame() {
    let dir = work("eight-hold");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_tick_every_frame_with("eight-hold", &game, &["A@0", "-A@2", "B@60", "-B@100"]);
}

/// Leaf aa7qmm: SELECT into the Chooser, whose own tileset streams behind
/// the change while its rows are painted: the paint spends the same playing
/// budget the band does, and the entry tick must still fit the frame.
#[test]
#[ignore = "pre-release: builds the music app and runs 420 frames of gbcli (about 3.5 s); green since the app yields to a seamless load (leaf a5SD72) and later changes"]
fn prerelease_an_eight_note_song_changes_scene_without_a_lag_frame() {
    let dir = work("eight-scene");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_tick_every_frame_with("eight-scene", &game, &["SELECT@0", "-SELECT@3"]);
}

/// Leaf `rilP2r`: every exit the app's four scenes have, driven on a heavy
/// song. A transition may take longer to draw (playtest decision 1), but the
/// step clock should not lose a tick. The frozen app still loses some on the
/// two entries to Stage (its first drawing; closing them is the game's
/// decision, in its own repo), so each window is held to the lag it has: a
/// compiler change that adds a lagging frame fails here.
#[test]
#[ignore = "pre-release: builds the music app and runs 3010 frames of gbcli; a ratchet on lag frames"]
fn prerelease_no_screen_transition_loses_more_frames_than_it_did() {
    let dir = work("transitions");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_transition_sweep(&game);
}

/// The app's exits, in the order the sweep drives them, with the frame each
/// press lands on: Stage>Select>Chooser (its bar focused), the bar's
/// Right>Options, its Left>Chooser, Down into the first row (the one press
/// that is a focus, not an exit, which lets A open Flair), A>Flair,
/// B>Chooser, Select>Stage, Select>Chooser, Right>Options, B>Stage.
/// (Chooser's B and Options' Select are the same `goto` as the A and B here.)
const TRANSITIONS: &[(&str, &str, u32)] = &[
    ("Stage>Chooser", "SELECT", 10),
    ("Chooser>Options", "RIGHT", 310),
    ("Options>Chooser", "LEFT", 610),
    ("Chooser>Band rows", "DOWN", 910),
    ("Chooser>Flair", "A", 1210),
    ("Flair>Chooser", "B", 1510),
    ("Chooser>Stage", "SELECT", 1810),
    ("Stage>Chooser", "SELECT", 2110),
    ("Chooser>Options", "RIGHT", 2410),
    ("Options>Stage", "B", 2710),
];

/// The lag frames each named window has today; every other window has none.
const LAGS: &[(&str, usize)] = &[("Chooser>Stage", 4), ("Options>Stage", 4)];

/// Frames from one press to the next. A scene entry streams its tileset (about
/// 46 ticks) and, when it holds sprites the old scene did not, every slot of
/// them: the screens each hold a tileset of their own, so a return to Stage
/// streams its 244 tiles, and the queue's backlog can starve that stream for
/// 300 ticks. The window is the entry's whole settle, so its tail cannot be
/// blamed on the next press.
const TRANSITION_WINDOW: u32 = 300;

/// Builds `game`, drives `TRANSITIONS` in one run, and holds each window to
/// its [`LAGS`] and the whole run to a tick for every other frame.
fn a_transition_sweep(game: &Path) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("transitions-rom");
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
    let keys = TRANSITIONS
        .iter()
        .map(|(_, key, at)| format!("{key}@{at} -{key}@{}", at + 3))
        .collect::<Vec<_>>()
        .join(" ");
    let measured_frames = (TRANSITIONS[TRANSITIONS.len() - 1].2 + TRANSITION_WINDOW).to_string();
    let measured = run(
        &bin,
        &dir,
        "m",
        &[
            "--frames",
            &measured_frames,
            "--frame-budget",
            "--read",
            &ticks,
            "--keys",
            &keys,
        ],
    );
    let after = measured["reads"][0]["value"].as_u64().unwrap();
    let frames = measured["frame_budget"]["frames"].as_array().unwrap();
    let mut bad = Vec::new();
    for (i, (label, _, at)) in TRANSITIONS.iter().enumerate() {
        let end = TRANSITIONS
            .get(i + 1)
            .map(|next| next.2)
            .unwrap_or(at + TRANSITION_WINDOW);
        let lagging: Vec<u64> = frames
            .iter()
            .filter(|f| {
                let n = f["frame"].as_u64().unwrap();
                n >= u64::from(*at)
                    && n < u64::from(end)
                    && f["lag"] == true
                    && f["lcd_off"] == false
            })
            .map(|f| f["frame"].as_u64().unwrap())
            .collect();
        let allowed = LAGS.iter().find(|l| l.0 == *label).map_or(0, |l| l.1);
        if lagging.len() > allowed {
            bad.push(format!(
                "{label} (frames {at}..{end}): {} lag frames, first at {}",
                lagging.len(),
                lagging[0]
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "these transitions lost frames:\n{}",
        bad.join("\n")
    );
    let allowed: usize = LAGS.iter().map(|l| l.1).sum();
    let frames_run = u64::from(TRANSITIONS[TRANSITIONS.len() - 1].2 + TRANSITION_WINDOW);
    assert!(
        after - before >= frames_run - allowed as u64,
        "{} ticks in {frames_run} frames: more were lost than the windows' lag",
        after - before
    );
}

/// Leaf `rilP2r`: changing a band member in a row, in each of the four rows
/// and both directions, must not cost a frame: the sprite's part change and
/// the row's repaint spend the playing budget, and the song keeps its time.
#[test]
#[ignore = "pre-release: builds the music app and runs 1000 frames of gbcli; passes since the song became one record, partly by phase (issue 3H14Tr)"]
fn prerelease_a_band_member_change_in_a_row_keeps_time() {
    let dir = work("row-change");
    let game = composed_app(&dir, [2, 2, 2, 2]);
    a_row_change_keeps_time(&game);
}

/// Builds `game`, opens the Chooser, enters its first row, then presses
/// RIGHT on rows 0 to 3 and LEFT back, holding the run to no lagging frame
/// and a tick a frame.
fn a_row_change_keeps_time(game: &Path) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = work("row-change-rom");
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
    // Open the Chooser and let its change settle before the measured run.
    run(
        &bin,
        &dir,
        "m",
        &[&name, "--frames", "200", "--keys", "SELECT@20 -SELECT@23"],
    );
    let before = run(&bin, &dir, "m", &["--frames", "1", "--read", &ticks])["reads"][0]["value"]
        .as_u64()
        .unwrap();
    // RIGHT on each row (down into the first, and between them), then LEFT back up the rows.
    let keys = "DOWN@4 -DOWN@7 RIGHT@10 -RIGHT@13 DOWN@40 -DOWN@43 RIGHT@70 -RIGHT@73 \
                DOWN@100 -DOWN@103 RIGHT@130 -RIGHT@133 DOWN@160 -DOWN@163 \
                RIGHT@190 -RIGHT@193 UP@220 -UP@223 LEFT@250 -LEFT@253 \
                UP@280 -UP@283 LEFT@310 -LEFT@313 UP@340 -UP@343 LEFT@370 -LEFT@373";
    let measured = run(
        &bin,
        &dir,
        "m",
        &[
            "--frames",
            "800",
            "--frame-budget",
            "--read",
            &ticks,
            "--keys",
            keys,
        ],
    );
    let after = measured["reads"][0]["value"].as_u64().unwrap();
    let frames = measured["frame_budget"]["frames"].as_array().unwrap();
    let lagging: Vec<u64> = frames
        .iter()
        .filter(|f| f["lag"] == true && f["lcd_off"] == false)
        .map(|f| f["frame"].as_u64().unwrap())
        .collect();
    assert!(
        lagging.is_empty(),
        "a band-member change lost frames: {:?}",
        lagging
    );
    assert_eq!(after - before, 800, "ticks run in 800 frames");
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
