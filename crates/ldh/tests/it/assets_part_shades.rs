//! A part sheet's shades composed through the sprite's own sheet's index
//! order (rulings ▸ Hundred-ninth round 5, question 782 (a); leaf
//! p0maBu): gbcli numbers each sheet's opaque shades by the shades that
//! sheet uses, lightest first, and answers that order as the sheet's OBP
//! (`ImageAsset::obp`), so ldh-assets maps each part pixel's index to its
//! shade through the part sheet's OBP and back to an index through the
//! sprite's, refusing a shade the sprite's sheet has no index for. And
//! the parted sheets convert in the program's one `assets` request,
//! marked stored (`resident: false`; question 784 (b)).

use std::fs;
use std::path::{Path, PathBuf};

use ldh_ir::lir::PartsArt;

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

const SRC: &str = "game G { target: dmg, edition: 1 }
sprite lead 8x16 from \"lead.pixels\" (rest)
  part who (a)
  part hat from \"hat.pixels\" (bare, cap)
scene S {
  wait 1
}
start S
";

/// Pixel text of `width` x 16 whose every row is `row`, in the four DMG
/// grays (`1` light, `2` dark, `3` black, `.` clear).
fn pixels(width: u32, row: &str) -> String {
    let rows: String = (0..16).map(|_| format!("{row}\n")).collect();
    format!(
        "format gbcli-pixels 1\nsize {width} 16\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assets-part-shades")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `SRC` composed with the creature's row `lead` and the cap's row `cap`
/// (the bare hat clear beside it), or ldh-assets' refusal; None without
/// gbcli.
fn composed(name: &str, lead: &str, cap: &str) -> Option<Result<PartsArt, String>> {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = scratch(name);
    fs::write(dir.join("lead.pixels"), pixels(8, lead)).unwrap();
    fs::write(
        dir.join("hat.pixels"),
        pixels(16, &format!("........{cap}")),
    )
    .unwrap();
    let parses = vec![ldh_syntax::check("g.ldh", SRC)];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let program = checked.runnable().expect("accepted");
    let plan = ldh_assets::plan(program, &dir);
    let art = ldh_assets::convert(&gbcli, &plan, &dir.join("work")).expect("converts");
    Some(
        ldh_assets::parts::parts(program, &art)
            .map(|mut p| p.remove(0))
            .map_err(|e| format!("{e:?}")),
    )
}

/// The color index of pixel `x` of row 0 of the unit `art` shows under
/// look `look` in its one slot.
fn index_at(art: &PartsArt, look: &[u16], x: usize) -> u8 {
    let unit = art.unit(art.entry(0, look).expect("painted"));
    let bit = 7 - x;
    ((unit[0] >> bit) & 1) | (((unit[1] >> bit) & 1) << 1)
}

/// A cap of dark gray and black, whose own sheet numbers them 1 and 2,
/// over a creature of all three shades (1, 2 and 3 by shade): the cap
/// draws them at the creature's 2 and 3, the shades it was drawn in.
#[test]
fn a_cap_of_two_dark_shades_composes_at_the_creatures_indices() {
    let Some(art) = composed("three", "11223333", "22333...") else {
        return;
    };
    let art = art.expect("composes");
    let bare: Vec<u8> = (0..8).map(|x| index_at(&art, &[0, 0], x)).collect();
    assert_eq!(bare, [1, 1, 2, 2, 3, 3, 3, 3], "the creature alone");
    let capped: Vec<u8> = (0..8).map(|x| index_at(&art, &[0, 1], x)).collect();
    assert_eq!(capped, [2, 2, 3, 3, 3, 3, 3, 3], "dark gray 2, black 3");
}

/// The creature's own indices are its sheet's order too: a creature of
/// dark gray and black numbers them 1 and 2, so a black cap draws at 2.
#[test]
fn a_part_follows_the_creatures_own_index_order() {
    let Some(art) = composed("two", "22223333", "333.....") else {
        return;
    };
    let art = art.expect("composes");
    let capped: Vec<u8> = (0..8).map(|x| index_at(&art, &[0, 1], x)).collect();
    assert_eq!(capped, [2, 2, 2, 1, 2, 2, 2, 2]);
}

/// A cap in a shade the creature's sheet has no index for is refused,
/// naming the sprite and the shade.
#[test]
fn a_part_shade_the_creature_has_no_index_for_is_refused() {
    let Some(art) = composed("missing", "11113333", "22......") else {
        return;
    };
    let e = art.expect_err("dark gray has no index in the creature's sheet");
    assert!(e.contains("lead") && e.contains("dark gray"), "{e}");
}

/// A parted sprite's sheets, its own and each part's, go in the plan's
/// one manifest marked stored, so gbcli leaves them out of the object
/// tiles a scene loads at once.
#[test]
fn a_parted_sprites_sheets_are_sent_stored() {
    let src = "game G { target: dmg, edition: 1 }\n\
               sprite lead 16x16 from \"lead.png\" (rest, sing)\n  part who (a, b)\n  part hat from \"art/hats.png\" (x, y, z)\n\
               sprite dot 8x16 from \"dot.png\" (only)\n\
               scene S {\n  wait 1\n}\nstart S\n";
    let p = plan_of(src, "game");
    let resident: Vec<(&str, bool)> = p
        .manifest
        .images
        .iter()
        .map(|i| (i.image.as_str(), i.resident))
        .collect();
    assert_eq!(
        resident,
        [
            ("sprites/lead.16x16.png", false),
            ("sprites/leadhat.16x16.png", false),
            ("sprites/dot.8x16.png", true),
        ]
    );
}
