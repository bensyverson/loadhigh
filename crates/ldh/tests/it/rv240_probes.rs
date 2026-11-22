//! Review rv240's probes of 1e5f63d1 at the CLI.
//!
//! F4 (MED): `is_palette_name` (moved to `ldh-ir/src/ast/asset.rs` and now
//! read by ldh-assets' stand-in choice) accepts a leading `_`, which gbcli
//! refuses (`a lowercase letter, then lowercase letters, digits or _`). So
//! D-PALETTE-NAME is silent on `palette _hero`, the plan sends it under its
//! own name, and `ldh build` fails — 09 ▸ Names and paths gbcli refuses says
//! `ldh check` catches these first. The probe marked
//! `#[ignore = "rv240 F4: …"]` asserts the refusal.
//!
//! The green probe below covers the case the commit's build test cannot:
//! a palette named a built-in with a **hex** entry, whose byte needs
//! gbcli's color answer under the stand-in (an all-gray palette builds from
//! the shades alone, so it would pass even if the stand-in sent no colors).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv240-palette-names")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), game).unwrap();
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

const HEX_GAME: &str = "game G { target: dmg, edition: 1 }
palette Bg (white, #f00, #0f0, black)
scene Play {
  bg.pal = Bg
  wait 1
}
start Play
";

/// A palette named a built-in keeps its name, warns, and builds with a hex
/// entry: gbcli's shade answer reaches it under the plan's stand-in.
#[test]
fn a_builtin_spelled_name_builds_with_a_hex_entry() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("hex", HEX_GAME);
    let out = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(dir.join("g.gb").is_file(), "{text}");
}

const UNDERSCORE_GAME: &str = "game G { target: dmg, edition: 1 }
palette _hero (white, lightgray, darkgray, black)
scene Play {
  bg.pal = _hero
  wait 1
}
start Play
";

/// A palette name gbcli refuses is D-PALETTE-NAME's, which `ldh check`
/// catches first (09 ▸ Names and paths gbcli refuses).
#[test]
fn a_leading_underscore_is_refused_by_check() {
    let dir = scratch("underscore", UNDERSCORE_GAME);
    let out = ldh(&dir, None, &["check", "g.ldh"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("D-PALETTE-NAME"),
        "the check is silent: {text}"
    );
    assert_ne!(out.status.code(), Some(0), "{text}");
}

/// The harm F4 named, closed at the check: the same game builds no ROM,
/// and says which name it refused rather than relaying gbcli's exit 4.
#[test]
fn the_name_gbcli_refuses_stops_the_build_at_the_check() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("underscore-build", UNDERSCORE_GAME);
    let out = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(4), "{text}");
    assert!(text.contains("D-PALETTE-NAME"), "{text}");
    assert!(!text.contains("can't name a palette"), "{text}");
    assert!(!dir.join("g.gb").is_file(), "{text}");
}
