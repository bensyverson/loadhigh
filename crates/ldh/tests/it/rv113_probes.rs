//! Review rv113's probes of `ldh build` (commit 79b0a330).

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

/// 07 ▸ "Files are named relative to the working directory": with no
/// `--out`, the ROM's default path `build/<game>.gb` is printed absolute.
#[test]
#[ignore = "red probe: review rv113, leaf 37VvNc"]
fn rv113_default_rom_path_is_named_from_the_working_directory() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rv113-default-out");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/programs/r13-wait.ldh");
    fs::copy(src, dir.join("g.ldh")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("build/g.gb").is_file(), "{stdout}");
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(v["result"]["rom"], "build/g.gb", "{stdout}");
}
