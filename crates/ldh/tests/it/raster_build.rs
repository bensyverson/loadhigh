//! Review rv187 F3 (leaf pRCUTB): raster bands' words must fit beside a
//! full game's. The scroller (examples/scroller/scroller.ldh), its HUD swapped
//! for a band (a scene with both was refused by name then), overflowed
//! HRAM by a byte at link, reported as a compiler defect; the bands' cold
//! words now live in WRAM. With its HUD kept beside a band (leaf Z0fLkr)
//! it overflowed again until the HUD's words and the bands' camera scroll
//! moved to WRAM too. The build needs gbcli: without one it says so and
//! passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The scroller with its `hud top 1` and the fixed layer's text replaced
/// by one band, in `work` beside a link to its assets.
fn scroller_with_a_band(work: &Path) -> PathBuf {
    let src = fs::read_to_string(repo().join("examples/scroller/scroller.ldh")).unwrap();
    let hud = "  hud top 1\n";
    let text = "    text \"♥{lives}  ●{coins}\" at (0, 0) on fixed\n";
    assert!(
        src.contains(hud) && src.contains(text),
        "the scroller's HUD moved"
    );
    let src = src
        .replacen(hud, "  raster sky\n", 1)
        .replacen(text, "", 1)
        .replacen(
            "scene Play {",
            "raster sky scroll.y {\n  lines 0..8: 0\n}\n\nscene Play {",
            1,
        );
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).unwrap();
    std::os::unix::fs::symlink(repo().join("examples/scroller/assets"), work.join("assets"))
        .unwrap();
    let file = work.join("scrollband.ldh");
    fs::write(&file, src).unwrap();
    file
}

#[test]
fn the_scroller_with_a_band_builds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = repo().join("target/tmp/ldh-raster-build");
    let file = scroller_with_a_band(&work);
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg(&file)
        .current_dir(&work)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Leaf Z0fLkr (rulings ▸ Hundred-nineteenth round 1): the scroller with
/// its `hud top 1` kept and a band beside it, by line through the HUD's
/// split, builds: one STAT schedule, and the HUD's words and the bands'
/// beside a full game's.
#[test]
fn the_scroller_with_its_hud_and_a_band_builds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = repo().join("target/tmp/ldh-raster-hud-build");
    let src = fs::read_to_string(repo().join("examples/scroller/scroller.ldh")).unwrap();
    let hud = "  hud top 1\n";
    assert!(src.contains(hud), "the scroller's HUD moved");
    let src = src
        .replacen(hud, "  hud top 1\n  raster sky\n", 1)
        .replacen(
            "scene Play {",
            "raster sky scroll.x {\n  lines 0..24: line & 3\n}\n\nscene Play {",
            1,
        );
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();
    std::os::unix::fs::symlink(repo().join("examples/scroller/assets"), work.join("assets"))
        .unwrap();
    let file = work.join("scrollhud.ldh");
    fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg(&file)
        .current_dir(&work)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
