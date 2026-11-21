//! Leaf JyB5G2: each declared palette goes to gbcli as one of its own
//! `NamedPalettes` (09 ▸ Palettes), and gbcli answers its BGP byte by the
//! project's shade rule, so `ldh` holds no copy of the rule (04 §7 ▸ The
//! background's palette). The grays go as gbcli's known gray palette,
//! `#ffffff #aaaaaa #555555 #000000`.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{GbcPalette, NamedPalette, Rgb555};

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

const FLASH: &str = "game Flash { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
palette red (white, #fca, #a54b0c, #000)
scene S {
  wait 1
}
start S
";

fn gray(v: u8) -> Rgb555 {
    Rgb555::from_rgb888(v, v, v)
}

#[test]
fn each_palette_goes_to_gbcli_with_its_colors() {
    let p = plan_of(FLASH, "game");
    let (w, l, d, b) = (gray(0xff), gray(0xaa), gray(0x55), gray(0));
    assert_eq!(
        p.manifest.palettes.palettes,
        vec![
            NamedPalette {
                name: "normal".into(),
                colors: GbcPalette([w, l, d, b]),
            },
            NamedPalette {
                name: "inverted".into(),
                colors: GbcPalette([b, d, l, w]),
            },
            NamedPalette {
                name: "red".into(),
                colors: GbcPalette([
                    w,
                    Rgb555::from_rgb888(0xff, 0xcc, 0xaa),
                    Rgb555::from_rgb888(0xa5, 0x4b, 0x0c),
                    b
                ]),
            },
        ]
    );
    assert_eq!(
        p.manifest.palettes.dmg, None,
        "the art's shade rule stays gbcli's"
    );
    assert!(p.manifest.images.is_empty());
    assert!(!p.is_empty(), "palettes alone are something to convert");
}

/// A name gbcli refuses (`[a-z][a-z0-9_]*`, never `dmg`), which the
/// checker does not refuse yet, is not sent: one would stop the whole
/// conversion, every image with it. Such a palette has no byte.
#[test]
fn a_palette_named_as_gbcli_refuses_is_not_sent() {
    let src = "game G { target: dmg, edition: 1 }
palette Loud (white, lightgray, darkgray, black)
palette dmg (white, lightgray, darkgray, black)
palette ok_2 (white, lightgray, darkgray, black)
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    let names: Vec<&str> = p
        .manifest
        .palettes
        .palettes
        .iter()
        .map(|n| n.name.as_str())
        .collect();
    assert_eq!(names, ["ok_2"]);
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assets-palettes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// gbcli answers each palette's byte, with no image to convert: the
/// identity is `$E4`, the flash's inverse `$1B` (09 ▸ Palettes).
#[test]
fn gbcli_answers_each_palettes_bgp_byte() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("bytes");
    let p = plan_of(FLASH, dir.to_str().unwrap());
    let art = ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts");
    assert_eq!(art.palettes.get("normal"), Some(&0xE4));
    assert_eq!(art.palettes.get("inverted"), Some(&0x1B));
    // #fca is lighter than lightgray, #a54b0c darker than darkgray: gbcli's
    // plain nearest shade, with no art to stretch over.
    assert!(art.palettes.contains_key("red"), "{:?}", art.palettes);
    assert!(art.images.is_empty());
}
