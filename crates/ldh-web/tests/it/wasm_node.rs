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
