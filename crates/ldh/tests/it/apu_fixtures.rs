//! Leaf vrS2iH: fixtures/apu/ (the APU model's differential data) is what
//! scripts/apu_fixtures.py records from the current ldh and gbcli: the
//! register logs and SameBoy's WAVs are byte for byte the same.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

#[test]
#[ignore = "pre-release: records three ROMs' audio through gbcli (about 10 s)"]
fn prerelease_the_apu_fixtures_are_what_the_script_records() {
    let Some(gbcli) = gbcli() else {
        eprintln!("no gbcli: skipped");
        return;
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("apu-fixtures");
    let _ = fs::remove_dir_all(&out);
    let run = Command::new("python3")
        .arg("-I")
        .arg(repo.join("scripts/apu_fixtures.py"))
        .arg("--ldh")
        .arg(env!("CARGO_BIN_EXE_ldh"))
        .arg("--gbcli")
        .arg(&gbcli)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("python3 runs");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let frozen: PathBuf = repo.join("fixtures/apu");
    for name in ["pulse", "noise", "wave"] {
        for ext in ["log", "wav"] {
            let file = format!("{name}.{ext}");
            assert_eq!(
                fs::read(out.join(&file)).expect("recorded"),
                fs::read(frozen.join(&file)).expect("frozen"),
                "{file} differs: rerun scripts/apu_fixtures.py and review the diff"
            );
        }
    }
}
