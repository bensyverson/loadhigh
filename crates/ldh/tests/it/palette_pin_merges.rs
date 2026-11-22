//! What the DMG build's palette byte shows when a `shade` pin makes a
//! collision W-PALETTE-COLORS-MERGE warns of (review rv231 F3). A palette's
//! entry is a shade: a gray is its own, and a hex entry is its pin's shade
//! ahead of gbcli's rule (ldh-assets shade_table.rs ▸ `byte_of`). So a pin
//! making two entries one shade is a collision the checker holds both
//! halves of, and the three programs here pin the same pairs the checker
//! tests in crates/ldh-check/tests/it/palette_shape.rs.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("palette-pin-merges")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A background of four bright colors, none of the four DMG grays:
/// gbcli's stretched rule, so no hex entry's shade is a gray's by accident.
fn bright() -> String {
    let mut rows = String::new();
    for y in 0..144 {
        for x in 0..160 {
            rows.push(
                "..112233"[((x / 8) + (y / 8)) % 8..][..1]
                    .chars()
                    .next()
                    .unwrap(),
            );
        }
        rows.push('\n');
    }
    format!(
        "format gbcli-pixels 1\nsize 160 144\ncolor . #eeeeee\ncolor 1 #dddddd\ncolor 2 #cccccc\ncolor 3 #bbbbbb\nrows 0 0\n{rows}"
    )
}

/// Each of `name`'s four entries as the built byte spells it, low entry
/// first, with the checker's W-PALETTE-COLORS-MERGE lines.
fn built(src: &str, name: &str) -> (Vec<u8>, Vec<String>) {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let warns: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
        .map(|d| d.message.clone())
        .collect();
    let typed = checked.runnable().unwrap_or_else(|| {
        panic!(
            "{:?}",
            checked
                .diagnostics
                .iter()
                .map(|d| (d.code.name(), d.message.clone()))
                .collect::<Vec<_>>()
        )
    });
    let dir = scratch(name);
    fs::write(dir.join("pic.pixels"), bright()).unwrap();
    let plan = ldh_assets::plan(typed, &dir);
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return (Vec::new(), warns);
    };
    let art = ldh_assets::convert(&bin, &plan, &dir.join("work")).expect("gbcli converts");
    let byte = *art.palettes.get(name).expect("the palette's byte");
    let entries = (0..4).map(|i| (byte >> (2 * i)) & 3).collect();
    (entries, warns)
}

/// A pin that moves `#aaaaaa` onto `lightgray`'s shade: entries 1 and 2
/// both build shade 1, and the warning names the pin's shade.
#[test]
fn a_pin_that_puts_a_spelling_on_a_grays_shade_warns() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli");
        return;
    }
    let src = "game G { target: dmg, edition: 1 }
picture pic 160x144 from \"pic.pixels\"
palette p (white, lightgray, #aaaaaa, black)
shade #aaaaaa lightgray
scene S {
  bg.pal = p
  wait 1
}
start S
";
    let (entries, warns) = built(src, "p");
    eprintln!("entries {entries:?} warnings {warns:?}");
    assert_eq!(entries, [0, 1, 1, 3]);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert!(
        warns[0].contains("lightgray and #aaaaaa both build shade 1"),
        "{warns:?}"
    );
}

/// Two hex colors pinned to one shade: neither shares the other's RGB555,
/// and both build shade 0.
#[test]
fn two_hex_colors_pinned_to_one_shade_warn() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli");
        return;
    }
    let src = "game G { target: dmg, edition: 1 }
picture pic 160x144 from \"pic.pixels\"
palette q (#f00, #0f0, lightgray, black)
shade #f00 white
shade #0f0 white
scene S {
  bg.pal = q
  wait 1
}
start S
";
    let (entries, warns) = built(src, "q");
    eprintln!("entries {entries:?} warnings {warns:?}");
    assert_eq!(entries, [0, 0, 1, 3]);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert!(
        warns[0].contains("#f00 and #0f0 both build shade 0"),
        "{warns:?}"
    );
}

/// A pin moving white's spelling to black: the white pair is silent, and
/// the pinned spelling and the `black` entry both build shade 3, warned at
/// the later entry.
#[test]
fn a_spelling_pinned_onto_a_gray_of_that_shade_warns_at_the_gray() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli");
        return;
    }
    let src = "game G { target: dmg, edition: 1 }
picture pic 160x144 from \"pic.pixels\"
palette r (white, #ffffff, lightgray, black)
shade #ffffff black
scene S {
  bg.pal = r
  wait 1
}
start S
";
    let (entries, warns) = built(src, "r");
    eprintln!("entries {entries:?} warnings {warns:?}");
    assert_eq!(entries, [0, 3, 1, 3]);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert!(
        warns[0].contains("#ffffff and black both build shade 3"),
        "{warns:?}"
    );
}
