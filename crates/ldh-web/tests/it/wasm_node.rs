//! The compiled wasm run under a real wasm runtime (Node), held to native:
//! a game's tick loop in the browser build gives the frame the native
//! build gives, byte for byte. The spike (project/2026-12-01-wasm32-spike.md)
//! only compiled; this runs.
//!
//! Pre-release: each case builds the release wasm (scripts/build-web.sh,
//! which writes web/ldh_web.wasm) and starts Node. Without `node` on PATH
//! they say so and pass.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ldh_player::Key;
use ldh_web::{Game, key_code};

use crate::support::{example, read_folder};

const FRAME_MS: f64 = 16.742_708;

/// A std.sound program (the APU's own pulse fixture) as a one-file game.
const PULSE: &str = include_str!("../../../../fixtures/apu/pulse.ldh");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn node() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Builds the wasm once per process.
fn wasm() -> PathBuf {
    static BUILT: std::sync::Once = std::sync::Once::new();
    BUILT.call_once(|| {
        let s = Command::new("sh")
            .arg(root().join("scripts/build-web.sh"))
            .status()
            .unwrap();
        assert!(s.success(), "scripts/build-web.sh failed");
    });
    root().join("web/ldh_web.wasm")
}

/// The wasm's last frame and update-loop milliseconds for `name`.
fn in_wasm(name: &str, ticks: u32, script: &str, tag: &str) -> (Vec<u8>, f64) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wasm-node-{tag}.rgba"));
    let o = Command::new("node")
        .arg(root().join("crates/ldh-web/tests/node/run.mjs"))
        .arg(wasm())
        .arg(example(name))
        .arg(ticks.to_string())
        .arg(script)
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert!(
        o.status.success(),
        "node failed: {}{stdout}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(stdout.contains("\"running\":true"), "{stdout}");
    let ms = stdout
        .split("\"ms\":")
        .nth(1)
        .and_then(|r| r.trim_end_matches(['}', '\n']).parse().ok())
        .expect("node prints the loop's ms");
    (std::fs::read(&out).unwrap(), ms)
}

/// The native frame and update-loop milliseconds for the same script.
fn native(name: &str, ticks: u32, script: &[(u32, Key, bool)]) -> (Vec<u8>, f64) {
    let mut game = Game::open(&read_folder(&example(name)));
    assert!(game.running(), "{}{}", game.diagnostics(), game.error());
    let start = Instant::now();
    for tick in 0..ticks {
        for (at, key, down) in script {
            if *at == tick {
                game.key(key_code(*key), *down);
            }
        }
        assert!(game.update_ms(FRAME_MS));
    }
    (
        game.frame().to_vec(),
        start.elapsed().as_secs_f64() * 1000.0,
    )
}

fn held(name: &str, ticks: u32, json: &str, script: &[(u32, Key, bool)]) {
    if !node() {
        eprintln!("skipped: no node on PATH");
        return;
    }
    let (wasm_frame, _) = in_wasm(name, ticks, json, name);
    let (native_frame, _) = native(name, ticks, script);
    assert_eq!(wasm_frame.len(), 160 * 144 * 4);
    assert!(wasm_frame == native_frame, "{name}: wasm frame != native");
    assert!(
        native_frame.chunks(4).any(|p| p[0] != 0xff),
        "{name}: a blank frame"
    );
}

#[test]
#[ignore = "pre-release: builds the release wasm and runs Node"]
fn prerelease_wasm_pong_frame_equals_native() {
    held(
        "pong",
        150,
        r#"[[5,"Enter",true],[6,"Enter",false],[100,"Down",true]]"#,
        &[
            (5, Key::Enter, true),
            (6, Key::Enter, false),
            (100, Key::Down, true),
        ],
    );
}

#[test]
#[ignore = "pre-release: builds the release wasm and runs Node"]
fn prerelease_wasm_pixel_text_game_frame_equals_native() {
    held(
        "haiku-platformer",
        120,
        r#"[[5,"Enter",true],[6,"Enter",false],[20,"Right",true]]"#,
        &[
            (5, Key::Enter, true),
            (6, Key::Enter, false),
            (20, Key::Right, true),
        ],
    );
}

/// The wasm's PCM for the APU fixture program `pulse`, after `ticks` ticks
/// at `rate`, as the bytes Node wrote (little-endian 16-bit, every update's
/// samples in order).
fn pcm_in_wasm(ticks: u32, rate: u32) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wasm-node-pulse");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pulse.ldh"), PULSE).unwrap();
    pcm_of_folder(&dir, ticks, rate)
}

/// The wasm's PCM for the game in `dir`, as [`pcm_in_wasm`] reads it.
fn pcm_of_folder(dir: &Path, ticks: u32, rate: u32) -> Vec<u8> {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wasm-node-pcm");
    std::fs::create_dir_all(&out).unwrap();
    let rgba = out.join("last.rgba");
    let pcm = out.join("pcm.i16");
    let o = Command::new("node")
        .arg(root().join("crates/ldh-web/tests/node/run.mjs"))
        .arg(wasm())
        .arg(dir)
        .arg(ticks.to_string())
        .arg("[]")
        .arg(&rgba)
        .arg(&pcm)
        .arg(rate.to_string())
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "node failed: {}{}",
        String::from_utf8_lossy(&o.stderr),
        String::from_utf8_lossy(&o.stdout)
    );
    std::fs::read(&pcm).unwrap()
}

/// The same program's PCM on the native build, in the same byte layout.
fn pcm_native(ticks: u32, rate: u32) -> Vec<u8> {
    let mut files = ldh_web::Files::new();
    files.add("pulse.ldh", PULSE.as_bytes().to_vec());
    let mut game = Game::open(&files);
    assert!(game.running(), "{}{}", game.diagnostics(), game.error());
    assert!(game.set_sound_rate(rate));
    let mut bytes = Vec::new();
    for _ in 0..ticks {
        assert!(game.update_ms(FRAME_MS));
        bytes.extend(game.pcm().iter().flat_map(|s| s.to_le_bytes()));
    }
    bytes
}

/// The page's sound is the native sound, byte for byte: the same
/// register writes through the same APU model, run as wasm.
#[test]
#[ignore = "pre-release: builds the release wasm and runs Node"]
fn prerelease_wasm_pcm_equals_native() {
    if !node() {
        eprintln!("skipped: no node on PATH");
        return;
    }
    // 90 ticks reach the program's strikes, a sweep, a stop and a master change.
    let (ticks, rate) = (90, 44_100);
    let wasm_pcm = pcm_in_wasm(ticks, rate);
    let native_pcm = pcm_native(ticks, rate);
    assert!(!wasm_pcm.is_empty());
    assert!(
        wasm_pcm.chunks(2).any(|s| s != [0, 0]),
        "the sound effects are audible, not silence"
    );
    assert!(wasm_pcm == native_pcm, "wasm PCM != native PCM");
}

/// A game with a song, as wasm: the shmup's title plays its theme with no
/// key, converted in the wasm itself (no gbcli) and driven by the Rust song
/// driver beside the effects. The PCM is not silence and is the native
/// build's, byte for byte.
#[test]
#[ignore = "pre-release: builds the release wasm and runs Node"]
fn prerelease_wasm_music_is_audible_and_equals_native() {
    if !node() {
        eprintln!("skipped: no node on PATH");
        return;
    }
    let (ticks, rate) = (150, 44_100);
    let wasm_pcm = pcm_of_folder(&example("shmup"), ticks, rate);
    let mut game = Game::open(&read_folder(&example("shmup")));
    assert!(game.running(), "{}{}", game.diagnostics(), game.error());
    assert_eq!(game.songs().len(), 1, "the shmup has a song");
    assert!(game.set_sound_rate(rate));
    let mut native_pcm = Vec::new();
    for _ in 0..ticks {
        assert!(game.update_ms(FRAME_MS));
        native_pcm.extend(game.pcm().iter().flat_map(|s| s.to_le_bytes()));
    }
    assert!(
        wasm_pcm.chunks(2).any(|s| s != [0, 0]),
        "the theme is audible in the wasm, not silence"
    );
    assert!(wasm_pcm == native_pcm, "wasm PCM != native PCM");
    assert_eq!(game.music_error(), "");
}

/// The page's jitter buffer (web/ring.js) under Node; needs no wasm.
#[test]
#[ignore = "pre-release: runs Node"]
fn prerelease_ring_buffer_holds_a_late_frame_without_a_click() {
    if !node() {
        eprintln!("skipped: no node on PATH");
        return;
    }
    let o = Command::new("node")
        .arg(root().join("crates/ldh-web/tests/node/ring.mjs"))
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stderr),
        String::from_utf8_lossy(&o.stdout)
    );
}

/// Records, does not assert (a time bound would be a prerelease_timing_
/// test, and a busy core fails those by chance): per-tick ms under wasm in
/// Node against native, for Pong and the scroller. Run with `--nocapture`.
#[test]
#[ignore = "pre-release: builds the release wasm and runs Node; prints timings"]
fn prerelease_wasm_tick_time_is_recorded() {
    if !node() {
        eprintln!("skipped: no node on PATH");
        return;
    }
    for (name, ticks) in [("pong", 600u32), ("scroller", 600)] {
        let (_, wasm_ms) = in_wasm(name, ticks, "[]", &format!("time-{name}"));
        let (_, native_ms) = native(name, ticks, &[]);
        let per = |ms: f64| ms / f64::from(ticks);
        eprintln!(
            "{name}: {ticks} ticks, wasm (node) {:.3} ms/tick, native {:.3} ms/tick, x{:.1}",
            per(wasm_ms),
            per(native_ms),
            wasm_ms / native_ms
        );
    }
}
