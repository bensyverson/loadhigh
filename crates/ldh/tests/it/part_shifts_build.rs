//! A later part's `shift` through the whole build (04 §7 ▸ Sprite parts,
//! shifts; leaf oKMkVI): `ldh build` converts the art with gbcli, composes
//! each frame with the part moved, and warns W-PART-CLIPPED of every painted
//! pixel a shift moves past the frame's edge. What a shifted look shows, on
//! the interpreter and the ROM, flipped or not, is ldh-oracle's
//! sprite_parts_shift.rs. Needs gbcli (`LDH_GBCLI`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

/// A creature of two frames and a hat of two variants, the cap's column of
/// ink at its frame's right edge; `shift` is the rule line.
fn game(shift: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
sprite lead 8x16 from \"lead.pixels\" (rest, sing)
  part who (a)
  part hat from \"hat.pixels\" (bare, cap)
{shift}actor Singer 8x16 sprite lead {{
}}
scene S {{
  spawn Singer
  lead.hat = .cap
  loop {{ yield }}
}}
start S
"
    )
}

/// Pixel text of `columns` x 16, every row `row`; `.` is clear, `3` black.
fn pixels(columns: u32, row: &str) -> String {
    let rows: String = (0..16).map(|_| format!("{row}\n")).collect();
    format!(
        "format gbcli-pixels 1\nsize {columns} 16\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

fn scratch(name: &str, shift: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("part-shifts-build")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // The creature's two frames side by side, a light body.
    fs::write(dir.join("lead.pixels"), pixels(16, "11111111........")).unwrap();
    // The bare hat's frame clear; the cap's inks its right column.
    fs::write(dir.join("hat.pixels"), pixels(16, "...............3")).unwrap();
    fs::write(dir.join("game.ldh"), game(shift)).unwrap();
    dir
}

fn build(dir: &Path) -> Option<Output> {
    let gbcli = gbcli()?;
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "game.ldh", "--out", "out.gb", "--json"])
        .env("LDH_GBCLI", gbcli)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs");
    Some(o)
}

fn warnings(o: &Output) -> Vec<String> {
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    v["warnings"]
        .as_array()
        .map(|a| a.iter().map(|w| w.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn a_shift_past_the_edge_warns_with_the_pixels_dropped() {
    let dir = scratch("clip", "    shift who.a (sing: (1, 0))\n");
    let Some(o) = build(&dir) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let w = warnings(&o);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].contains(
            "warning[W-PART-CLIPPED]: part hat of sprite lead: 16 pixels of cap are shifted outside the 8x16 frame in sing under who.a, and dropped"
        ),
        "{w:?}"
    );
}

#[test]
fn a_shift_inside_the_edge_warns_of_nothing() {
    let dir = scratch("inside", "    shift who.a (sing: (-1, 0))\n");
    let Some(o) = build(&dir) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(warnings(&o), Vec::<String>::new());
}

#[test]
fn a_game_without_shifts_builds_as_before() {
    let dir = scratch("none", "");
    let Some(o) = build(&dir) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(warnings(&o), Vec::<String>::new());
}
