//! A banked game's font tiles are a plan unit, not ROM0 data: examples/rpg
//! (banked, 60 game-font glyphs) must still build with the built-in font
//! (09 Revision 1750), its ROM0 within the plan's headroom. Needs gbcli
//! (`LDH_GBCLI`); without one the test says so and passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

#[test]
fn a_banked_game_with_the_built_in_font_still_fits_rom0() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("font-tiles-banked");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let rpg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rpg");
    let o = Command::new("cp")
        .arg("-R")
        .arg(&rpg)
        .arg(dir.join("rpg"))
        .output()
        .unwrap();
    assert!(o.status.success());
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["budget", "rpg.ldh", "--json"])
        .current_dir(dir.join("rpg"))
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{text}");
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    let banks = v["result"]["rom"]["banks"].as_array().unwrap();
    let rom0 = banks.iter().find(|b| b["bank"] == 0).unwrap();
    let used = rom0["used"].as_u64().unwrap();
    assert!(used <= 16_384 - 256, "ROM0 holds {used} bytes");
}
