//! A canvas at the CLI (04 §7 ▸ Canvases; leaf rGCEBO): `ldh check`
//! accepts a program that draws, `ldh run` runs it and `ldh trace`
//! records each canvas's checksum and dirty tiles, `ldh build` builds it,
//! `ldh test --on both` judges it on the ROM, and `ldh budget` names its
//! tiles and save bytes.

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

/// The cartridge builds a canvas since leaf rGCEBO (this test asserted
/// the refusal before it).
#[test]
fn ldh_build_builds_a_program_that_draws() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("build");
    let (code, text) = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(dir.join("g.gb").exists(), "{text}");
}

/// `ldh test --on both` of a program that draws: the record's
/// `canvases.<name>` stands for `ink_at` and `pending` on the ROM, so an
/// `expect` reading them is judged, and a `screen` over a blitted canvas
/// reads each cell's tile from its first slot (test_rom_reads.rs).
#[test]
fn ldh_test_on_both_judges_a_canvas_and_its_screen() {
    crate::test_on_rom_fonts::passes_on_both(
        "canvas-both",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
var busy: bool = true
scene S {
  blit(pad, 2, 1)
  plot(pad, 1, 2, 3)
  hline(pad, 0, 15, 9, 1)
  wait 1
  busy = pad.pending
  loop { yield }
}
start S
test Draws \"a canvas judged on both\" {
  tick 3
  expect ink_at(pad, 1, 2) == 3
  expect ink_at(pad, 4, 9) == 1
  expect pad.pending == false
  expect busy == false
  screen \"pad.png\"
}
",
    );
}

const TWO_SCENES: &str = "game G { target: dmg, edition: 1, sram: 8192 }
canvas pad 32x16
canvas keep 8x8 saved
var hp: u8 = 3 saved
scene Easel {
  plot(pad, 1, 2, 3)
  plot(keep, 0, 0, 1)
  save(0)
  goto Plain
}
scene Plain {
  plot(keep, 1, 1, 2)
  loop { yield }
}
scene Empty {
  loop { yield }
}
start Easel
";

/// `ldh budget` per scene that names a canvas: its canvases' tiles and
/// where each starts, against the 256 the background addresses; and the
/// save record's bytes with each `saved` canvas's (06 ▸ What `ldh budget`
/// says of a canvas). A scene that names none has no line.
#[test]
fn ldh_budget_names_each_scenes_canvas_tiles_and_the_saved_canvases_bytes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("budget");
    fs::write(dir.join("g.ldh"), TWO_SCENES).unwrap();
    let (code, text) = ldh(&dir, Some(&bin), &["budget", "g.ldh", "--wram"]);
    assert_eq!(code, Some(0), "{text}");
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("canvas tiles"))
        .take(4)
        .collect();
    assert_eq!(
        lines,
        [
            "canvas tiles by scene, of the 256 the background addresses:",
            // Tile 0 is the blank tile; the canvases' slots follow.
            "  scene Easel: 9 (pad 8 from tile 1, keep 1 from tile 9)",
            "  scene Plain: 1 (keep 1 from tile 9)",
            // hp's record 4 + 1, keep's 4 + 16, the end tag 2; the derived
            // slot count is capped at 255.
            "save record: 27 of a slot's 27 bytes in 255 slots, its canvases 16 (keep 16)",
        ],
        "{text}"
    );
    let (code, out) = ldh(&dir, Some(&bin), &["budget", "g.ldh", "--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let c = &v["result"]["canvases"];
    assert_eq!(c["scenes"][0]["scene"], "Easel", "{c}");
    assert_eq!(c["scenes"][0]["tiles"], 9, "{c}");
    assert_eq!(c["scenes"][0]["canvases"][1]["canvas"], "keep", "{c}");
    assert_eq!(c["scenes"][0]["canvases"][1]["first_tile"], 9, "{c}");
    assert_eq!(c["scenes"].as_array().map(Vec::len), Some(2), "{c}");
    assert_eq!(c["save"]["canvases"][0]["bytes"], 16, "{c}");
}

/// A program with no canvas: no canvas line and no `canvases` field.
#[test]
fn ldh_budget_of_a_program_without_a_canvas_says_nothing_of_one() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("budget-none");
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, text) = ldh(&dir, Some(&bin), &["budget", "g.ldh"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!text.contains("canvas"), "{text}");
    let (_, out) = ldh(&dir, Some(&bin), &["budget", "g.ldh", "--json"]);
    assert!(!out.contains("canvases"), "{out}");
}
