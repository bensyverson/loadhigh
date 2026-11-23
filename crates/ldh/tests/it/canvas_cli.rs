//! A canvas at the CLI while the interpreter alone runs one (04 §7 ▸
//! Canvases; leaf rGCEBO builds the cartridge's): `ldh check` accepts a
//! program that draws, `ldh run` runs it and `ldh trace` records each
//! canvas's checksum and dirty tiles, and `ldh build` refuses it at the
//! declaration (exit 5) with `ldh run` as the remedy.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1 }
canvas pad 128x96
scene Easel {
  blit(pad, 2, 1)
  plot(pad, 1, 2, 3)
  loop { yield }
}
start Easel
";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("canvas-cli")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), GAME).unwrap();
    dir
}

/// The exit code and everything printed.
fn ldh(dir: &Path, gbcli: Option<&Path>, args: &[&str]) -> (Option<i32>, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir);
    if let Some(bin) = gbcli {
        c.env("LDH_GBCLI", bin);
    }
    let o = c.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), text)
}

#[test]
fn ldh_check_accepts_a_program_that_draws() {
    let dir = scratch("check");
    let (code, text) = ldh(&dir, None, &["check", "g.ldh"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!text.contains("error["), "{text}");
}

#[test]
fn ldh_run_runs_a_program_that_draws() {
    let dir = scratch("run");
    let (code, text) = ldh(&dir, None, &["run", "g.ldh", "--logic-ticks", "2"]);
    assert_eq!(code, Some(0), "{text}");
}

#[test]
fn ldh_trace_records_the_canvas() {
    let dir = scratch("trace");
    let (code, text) = ldh(&dir, None, &["trace", "g.ldh", "--logic-ticks", "1"]);
    assert_eq!(code, Some(0), "{text}");
    // The plot landed in the first tick's display-off flush.
    assert!(
        text.contains(r#""canvases": {"pad": {"dirty": 0, "sum": "#),
        "{text}"
    );
}

#[test]
fn ldh_build_refuses_the_canvas_at_its_declaration() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("build");
    let (code, text) = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(code, Some(5), "{text}");
    assert!(
        text.contains("g.ldh:2: the backend does not lower a canvas `pad` yet"),
        "{text}"
    );
    // The interpreter runs it, so `ldh run` is the remedy.
    assert!(
        text.contains("ldh run g.ldh runs it on the interpreter"),
        "{text}"
    );
    assert!(!dir.join("g.gb").exists(), "{text}");
}
