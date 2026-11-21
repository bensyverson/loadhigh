//! Review rv220 probes of the palette shape's remaining edges
//! (7a4c81a4): two colors of one palette that collide (a repeat, or
//! `#f00` beside `#ff0000`, one color after RGB555 truncation) check
//! clean — palette_shape.rs counts 4 — and 09 ▸ Names and paths gbcli
//! refuses says gbcli refuses a repeat in its `dmg` palette, with
//! W-PALETTE-COLORS-MERGE named for it in 08's catalog but reported by
//! nothing. What does the conversion do with them?

use std::fs;
use std::path::{Path, PathBuf};

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv220-palettes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `src`'s checker diagnostics, printed: does anything refuse a palette
/// whose four colors collide?
#[test]
fn colliding_colors_check_clean() {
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
}

/// The same palettes through gbcli: does the conversion answer their BGP
/// bytes, or refuse them late?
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
    let p = plan_of(src, dir.to_str().unwrap());
    match ldh_assets::convert(&gbcli, &p, &dir.join("work")) {
        Ok(art) => {
            eprintln!("gbcli answered: {:?}", art.palettes);
        }
        Err(e) => {
            eprintln!("gbcli refused: {e:?}");
        }
    }
}
