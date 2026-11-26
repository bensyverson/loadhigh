//! A game too big for WRAM says so with the figures (leaf tGcOM4): `ldh
//! build` names the region that did not fit, what is left, each half's use
//! and the largest symbols; `ldh budget --wram` prints them as its report
//! instead of an `unsupported` error, as `--json` does. `--rom` alone
//! still fails: there is no ROM to measure. Each case needs gbcli
//! (`LDH_GBCLI`); without one it says so and passes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

/// Two arrays that leave neither half room for the 1,152-byte write queue.
const GAME: &str = "game G { target: dmg, edition: 1 }
var a: u8[3000]
var b: u8[3000]
scene S {
  text \"HI\" at (0, 0)
  loop { yield }
}
start S
";

fn run(name: &str, args: &[&str]) -> Option<Output> {
    let bin = gbcli()?;
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("budget-overrun")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("g.ldh"), GAME).unwrap();
    Some(
        Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(args)
            .current_dir(&dir)
            .env("LDH_GBCLI", bin)
            .output()
            .unwrap(),
    )
}

fn text(o: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[test]
fn a_build_names_the_region_its_bytes_and_each_halfs_use() {
    let Some(o) = run("build", &["build", "g.ldh"]) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(5), "{out}{err}");
    for part in [
        "unsupported",
        "overrun WRAM",
        "the write queue needs 1,152 bytes",
        "WRAM0 $C000",
        "WRAMX $D000",
        "wVar_a 3,000",
        "remedy: make room in WRAM",
        "ldh budget g.ldh --wram",
    ] {
        assert!(err.contains(part), "{part} not in: {err}");
    }
}

#[test]
fn budget_wram_prints_the_figures_instead_of_an_unsupported_error() {
    let Some(o) = run("text", &["budget", "g.ldh", "--wram"]) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, err) = text(&o);
    // The verdict is "no": over, as a game past its budget is.
    assert_eq!(o.status.code(), Some(1), "{out}{err}");
    assert!(err.is_empty(), "{err}");
    for part in [
        "wram over: ",
        "write queue needs 1,152 bytes",
        "7,936 bytes available",
        "WRAM0 $C000",
        "WRAMX $D000",
        "3,000  wVar_a",
        "3,000  wVar_b",
        "rev g.ldh ",
    ] {
        assert!(out.contains(part), "{part} not in: {out}");
    }
}

#[test]
fn budget_with_no_flag_prints_the_wram_report_too() {
    let Some(o) = run("both", &["budget", "g.ldh"]) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(1), "{out}{err}");
    assert!(out.contains("wram over: "), "{out}");
    assert!(out.contains("rom: not measured"), "{out}");
}

#[test]
fn budget_rom_alone_still_fails_there_is_no_rom() {
    let Some(o) = run("rom", &["budget", "g.ldh", "--rom"]) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(5), "{out}{err}");
    assert!(err.contains("overrun WRAM"), "{err}");
}

#[test]
fn budget_json_carries_the_figures() {
    let Some(o) = run("json", &["budget", "g.ldh", "--wram", "--json"]) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(1), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let w = &v["result"]["wram"];
    assert_eq!(v["result"]["over"], true, "{v}");
    assert_eq!(w["region"], "write queue", "{v}");
    assert_eq!(w["need"], 1152, "{v}");
    assert_eq!(w["capacity"], 7936, "{v}");
    assert_eq!(w["stack"], 256, "{v}");
    assert!(w["available"].as_u64().unwrap() < 1152, "{v}");
    assert_eq!(w["halves"][0]["name"], "WRAM0", "{v}");
    assert_eq!(w["halves"][1]["name"], "WRAMX", "{v}");
    assert_eq!(w["largest"][0]["symbol"], "wVar_a", "{v}");
    assert_eq!(w["largest"][0]["bytes"], 3000, "{v}");
}
