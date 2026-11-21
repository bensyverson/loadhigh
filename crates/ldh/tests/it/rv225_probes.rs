//! Review rv225's probe of W-PALETTE-COLORS-MERGE (commit 4f9796f7, leaf
//! `HSSJCz`) against the byte the DMG build makes. The checker judges two
//! colors by RGB555 truncation, but a DMG palette's entries are *shades*:
//! a gray entry is its named shade whatever the rule (ldh-assets
//! shade_table.rs ▸ `byte_of`; 04 Revision 1363), while a hex entry takes
//! gbcli's project rule. Under gbcli's stretched rule — chosen when the
//! art's colors are not a known palette and have a range — a hex spelling
//! of a gray can land on another shade.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv225-palettes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A background of four bright colors, none of the four DMG grays:
/// gbcli's stretched rule, whose darkest color is lighter than
/// `lightgray`, so a palette's `#aaaaaa` clamps to shade 3.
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

/// `lightgray` and `#aaaaaa` are one color in RGB555, so the checker
/// warns; with bright art gbcli's stretched rule answers `#aaaaaa` shade
/// 3 while the gray entry keeps its named shade 1. The red probe asserts
/// the invariant the warning claims — one shade for the pair it calls one
/// color — and fails at shades 1 and 3. `#bbbbbb` beside `#aaaaaa` is
/// distinct in RGB555, is never warned of, and builds as 3 and 3.
#[test]
#[ignore = "red probe: rv225 F5 lightgray and #aaaaaa build as shades 1 and 3 under gbcli's stretched rule and still warn as one color in RGB555"]
fn a_gray_and_its_hex_spelling_can_build_as_two_shades() {
    let src = "game G { target: dmg, edition: 1 }
picture pic 160x144 from \"pic.pixels\"
palette p (lightgray, #aaaaaa, #bbbbbb, white)
scene S {
  bg.pal = p
  wait 1
}
start S
";
    let (entries, warns) = built(src, "p");
    eprintln!("entries {entries:?} warnings {warns:?}");
    assert!(
        warns.iter().any(|w| w.contains("lightgray")
            && w.contains("#aaaaaa")
            && w.contains("one color in RGB555")),
        "the checker warns: {warns:?}"
    );
    assert_eq!(
        entries[0], entries[1],
        "one color in RGB555 builds as two shades: entries {entries:?}, warnings {warns:?}"
    );
}
