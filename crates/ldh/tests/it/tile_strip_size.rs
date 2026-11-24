//! D-TILES-STRIP-SIZE through `ldh` (08 Revision 1770): `ldh check` reads
//! each tileset strip's size from its PNG's header, with no gbcli, and
//! reports a strip that does not fit its maps' cell size as an ordinary
//! error; a verb that converts the art refuses it first, as `check_failed`,
//! before gbcli runs. The files here are headers alone: nothing reads
//! further.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A PNG's signature and header chunk for a `width` x `height` image: all
/// the size read takes.
fn header_png(width: u32, height: u32) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.extend_from_slice(&[8, 3, 0, 0, 0, 0, 0, 0, 0]);
    v
}

fn game(name: &str, cell: u8, strip: (u32, u32)) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("tile-strip-size")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    std::fs::write(
        dir.join("assets/tiles/ts.png"),
        header_png(strip.0, strip.1),
    )
    .unwrap();
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         tiles ts (grass, wall)\n\
         map field cell {cell} tiles ts legend {{ '.': grass, '#': wall }} \"\"\"\n.#\n\"\"\"\n\
         scene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    std::fs::write(dir.join("g.ldh"), src).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o: Output = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        // Neither case reaches gbcli: a missing one must not matter.
        .env("LDH_GBCLI", dir.join("no-such-gbcli"))
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

#[test]
fn ldh_check_reports_a_strip_that_does_not_fit_its_maps_cell() {
    let dir = game("check", 16, (56, 8));
    let (code, out) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("D-TILES-STRIP-SIZE"), "{out}");
    assert!(
        out.contains(
            "tiles ts: assets/tiles/ts.png is 56x8; its maps are cell 16, so its kinds are 16x16"
        ),
        "{out}"
    );
    assert!(
        out.contains("draw assets/tiles/ts.png as 64x16, in whole 16x16 kinds side by side"),
        "{out}"
    );
}

/// `game` with the map's `cell 8` left out, which defaults to 8, and a
/// comment that says `cell` where it means nothing.
fn game_default_cell(name: &str, comment: bool, strip: (u32, u32)) -> PathBuf {
    let dir = game(name, 8, strip);
    let note = if comment { "// not a cell size\n" } else { "" };
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n{note}\
         tiles ts (grass, wall)\n\
         map field tiles ts legend {{ '.': grass, '#': wall }} \"\"\"\n.#\n\"\"\"\n\
         scene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    std::fs::write(dir.join("g.ldh"), src).unwrap();
    dir
}

#[test]
fn ldh_check_reports_a_strip_against_the_default_cell_of_a_map_that_says_no_cell() {
    // 12 pixels is not whole 8-pixel kinds, and no word of the source is
    // `cell` (review rv271 F3).
    let dir = game_default_cell("default-cell", false, (12, 8));
    assert!(
        !std::fs::read_to_string(dir.join("g.ldh"))
            .unwrap()
            .contains("cell")
    );
    let (code, out) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("D-TILES-STRIP-SIZE"), "{out}");
    assert!(
        out.contains("assets/tiles/ts.png is 12x8; its maps are cell 8"),
        "{out}"
    );
}

#[test]
fn the_word_cell_in_a_comment_changes_nothing() {
    let fits = game_default_cell("comment-fits", true, (16, 8));
    let (code, out) = ldh(&fits, &["check", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    let bad = game_default_cell("comment-bad", true, (12, 8));
    let (code, out) = ldh(&bad, &["check", "g.ldh"]);
    assert_eq!(code, Some(1), "{out}");
}

#[test]
fn ldh_check_passes_a_strip_of_whole_cells_and_a_cell_8_map_over_any() {
    let fits = game("fits", 16, (48, 16));
    let (code, out) = ldh(&fits, &["check", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    let eight = game("eight", 8, (56, 8));
    let (code, out) = ldh(&eight, &["check", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn ldh_build_refuses_it_as_check_failed_before_gbcli_runs() {
    let dir = game("build", 16, (56, 8));
    let (code, out) = ldh(&dir, &["build", "g.ldh"]);
    assert_eq!(code, Some(4), "{out}");
    assert!(
        out.contains(
            "g.ldh does not check: 1 error; the first is g.ldh:2:1: D-TILES-STRIP-SIZE: tiles ts: "
        ),
        "{out}"
    );
}

#[test]
fn a_file_that_is_no_png_is_left_to_gbcli() {
    let dir = game("nonpng", 16, (56, 8));
    std::fs::write(
        dir.join("assets/tiles/ts.png"),
        b"not a png at all, 24 bytes+",
    )
    .unwrap();
    let (code, out) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}
