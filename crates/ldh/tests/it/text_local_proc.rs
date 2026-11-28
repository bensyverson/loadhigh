//! The DeepSeek DX finding `PkkxZK`: a text local stored in a top-level
//! `proc` and drawn with `text … at` was blank on the ROM (the optimizer's
//! liveness deleted the store, since a `TextPiece::Stored` is not an
//! operand) and right on the interpreter. The pass-level red test is
//! `opt_forward::a_text_drawn_from_a_stored_place_keeps_its_store`; this
//! holds the whole path, both executors, to the same promise.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `ldh`'s wall guard is host time; a pre-release run passes the same hour
/// the other ROM builds do (leaf AWPVOP).
const WALL_GUARD: u32 = 3600;

const GAME: &str = r#"game V { target: dmg, edition: 1 }
fn name_of() -> text { return "MINOR" }
proc draw_hud() {
  let a = "MAJOR"
  text a at (0, 0)
  let b = name_of()
  text b at (8, 0)
  let m = "<{a}>"
  text m at (0, 16)
}
scene S { every frame { draw_hud() } }
start S

test T1 "a proc draws its stored texts" in S {
  tick 2
  expect shown("MAJOR")
  expect shown("MINOR")
  expect shown("<MAJOR>")
}
"#;

#[test]
#[ignore = "pre-release: builds a ROM and runs both executors (about 1 s)"]
fn prerelease_a_procs_local_text_draws_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("proc_text");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("game.ldh"), GAME).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "test",
            &dir.display().to_string(),
            "--on",
            "both",
            "--wall-guard",
            &WALL_GUARD.to_string(),
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim())
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(out.status.code(), Some(0), "{v}");
    let r = &v["result"];
    assert_eq!(r["diverged"].as_u64(), Some(0), "{v}");
    assert_eq!(r["fail"].as_u64(), Some(0), "{v}");
    assert_eq!(r["error"].as_u64(), Some(0), "{v}");
}
