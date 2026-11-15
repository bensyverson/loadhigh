//! `ldh build [PATH] [--out FILE.gb]` (07 ▸ Verbs, the Act row; leaf
//! emtvDw): the game lowered, emitted and built through gbcli, writing the
//! ROM, its `.sym` beside it as gbcli's `--out FILE` does, and the layout
//! map the oracle reads beside both. The cases that build need gbcli:
//! `LDH_GBCLI`, else a sibling checkout's debug build; without one they say
//! so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-build")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh(gbcli: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(repo())
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("the ldh binary runs")
}

#[test]
fn build_writes_the_rom_its_sym_and_its_layout_map() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("writes");
    let rom = dir.join("wait.gb");
    let rom_arg = rom.display().to_string();
    let out = ldh(
        &bin,
        &[
            "build",
            "fixtures/programs/r13-wait.ldh",
            "--out",
            &rom_arg,
            "--json",
        ],
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(v["ok"], true, "{stdout}");
    assert_eq!(v["result"]["rom"], rom_arg, "{stdout}");
    let rom_bytes = fs::read(&rom).expect("the ROM");
    assert_eq!(rom_bytes.len(), 32 * 1024);
    assert_eq!(rom_bytes[0x147], 0x19, "MBC5");
    let sym = fs::read_to_string(dir.join("wait.sym")).expect("the .sym beside it");
    assert!(sym.contains("wReady"), "{sym}");
    let layout = fs::read_to_string(dir.join("wait.layout.json")).expect("the layout map");
    assert!(ldh_ir::Layout::from_json(&layout).is_ok(), "{layout}");
    assert_eq!(
        v["result"]["layout"],
        dir.join("wait.layout.json").display().to_string()
    );
}

/// A game the backend cannot lower yet is exit 5, unsupported, named, as
/// `ldh ir` gives it; nothing is built.
#[test]
fn build_refuses_a_game_the_backend_does_not_lower_yet() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("unsupported");
    let rom = dir.join("pong.gb").display().to_string();
    let out = ldh(
        &bin,
        &[
            "build",
            "fixtures/programs/pong.ldh",
            "--out",
            &rom,
            "--json",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let v: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    assert_eq!(v["error"]["code"], "unsupported");
    assert!(!Path::new(&rom).exists());
}
