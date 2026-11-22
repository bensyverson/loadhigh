//! W-PALETTE-NAME-BUILTIN at the CLI (Ben's ruling of 2026-11-21, leaf
//! `vHDTxj`): a palette named a built-in's spelling keeps its name, `ldh
//! check` warns and exits 0, and `ldh build` builds. gbcli refuses such a
//! name at deserialization, so the palette is sent under no name of its
//! own (09 Revision 1254); on the DMG target ldh-assets builds its byte
//! from gbcli's per-color answer, which the plan's colors still get.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1 }
palette Bg (white, lightgray, darkgray, black)
palette line (white, lightgray, darkgray, black)
scene Play {
  bg.pal = Bg
  wait 1
}
start Play
";

const WARNING: &str = "g.ldh:2:9 in palette Bg: warning[W-PALETTE-NAME-BUILTIN]: palette Bg spells the built-in bg; a later bg reads the palette\n  remedy: rename it to a name that is no built-in";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("palette-builtin-names")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), GAME).unwrap();
    dir
}

fn ldh(dir: &Path, gbcli: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir);
    if let Some(bin) = gbcli {
        c.env("LDH_GBCLI", bin);
    }
    c.output().unwrap()
}

#[test]
fn ldh_check_warns_and_exits_zero() {
    let dir = scratch("check");
    let out = ldh(&dir, None, &["check", "g.ldh"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.starts_with(WARNING), "{text}");
    assert!(
        text.contains("g.ldh:3:9 in palette line: warning[W-PALETTE-NAME-BUILTIN]: palette line"),
        "{text}"
    );
    assert!(!text.contains("error["), "{text}");
}

#[test]
fn ldh_build_builds_a_palette_named_a_builtin() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("build");
    let out = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(dir.join("g.gb").is_file(), "{text}");
}
