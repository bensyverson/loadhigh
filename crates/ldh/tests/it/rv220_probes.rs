//! Review rv220 probes of the palette shape's remaining edges
//! (7a4c81a4), superseded by the F3 fix: a palette whose colors repeat
//! after RGB555 truncation now draws W-PALETTE-COLORS-MERGE
//! (palette_shape.rs), and gbcli answers such a palette one merged BGP
//! byte (09 ▸ Names and paths gbcli refuses, corrected) — it never
//! refused a repeat.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv220-palettes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A palette whose colors repeat after RGB555 truncation warns once at
/// each later colliding color (W-PALETTE-COLORS-MERGE, palette_shape.rs):
/// a repeat, two hex spellings of one color, a repeated gray.
#[test]
fn colliding_colors_warn() {
    let src = "game G { target: dmg, edition: 1 }
palette dup (white, white, darkgray, black)
palette trunc (white, #f00, #ff0000, black)
palette gray_dup (lightgray, lightgray, white, black)
scene S {
  wait 1
}
start S
";
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let codes: Vec<&str> = checked.diagnostics.iter().map(|d| d.code.name()).collect();
    eprintln!("colliding colors: {codes:?}");
    assert!(
        codes
            .iter()
            .filter(|c| **c == "W-PALETTE-COLORS-MERGE")
            .count()
            == 3,
        "each colliding palette warns once: {codes:?}"
    );
}

/// The same palettes through gbcli, as ldh-assets builds their bytes since
/// `b0911701`: each entry from gbcli's per-color answer
/// (`ImagesMade.color_shades`, shade_table.rs ▸ `byte_of`), not from
/// gbcli's own `dmg_palettes`. The repeats build one shade (`dup` `$E0`,
/// `gray_dup` `$C5`, `trunc` `$E8`), what one color would give, never a
/// refusal — 09's claim that it refuses a repeat in its `dmg` palette was
/// wrong. The program warns (colliding_colors_warn), which does not refuse
/// the plan.
#[test]
fn colliding_colors_through_gbcli() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
palette dup (white, white, darkgray, black)
palette trunc (white, #f00, #ff0000, black)
palette gray_dup (lightgray, lightgray, white, black)
scene S {
  bg.pal = dup
  wait 1
}
start S
";
    let dir = scratch("collide");
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let typed = checked
        .runnable()
        .expect("W-PALETTE-COLORS-MERGE does not refuse the program");
    let p = ldh_assets::plan(typed, &dir);
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("gbcli merges");
    assert_eq!(art.palettes.get("dup"), Some(&0xE0));
    assert_eq!(art.palettes.get("gray_dup"), Some(&0xC5));
    assert_eq!(art.palettes.get("trunc"), Some(&0xE8));
}
