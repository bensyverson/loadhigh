//! Every sprite sheet's color indices are its shades (question 886 (a),
//! carrying out question 540 (b); leaf MhfzK0): gbcli numbers each sheet's
//! opaque shades by the shades that sheet uses, lightest first, and
//! answers that order as the sheet's OBP (`ImageAsset::obp`), so
//! ldh-assets maps each sheet's indices to their shades through that OBP,
//! plain sheets and part sheets alike, and both executors draw every
//! sheet through OBP `$E4`. A part's pixel then goes to its shade with no
//! regard to the shades the sprite's own sheet uses, and an opaque white
//! pixel, which no index shows under `$E4`, is refused. And the parted
//! sheets convert in the program's one `assets` request, marked stored
//! (`resident: false`; question 784 (b)).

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

/// A creature of dark gray and black draws them as 2 and 3, though its
/// sheet's gbcli order numbers them 1 and 2, so a black cap draws at 3.
/// (This asserted [2, 2, 2, 1, 2, 2, 2, 2] under question 782 (a), which
/// kept the creature's own sheet order and drew it a shade light under
/// OBP `$E4`; question 886 (a) draws every sheet at its shades.)
#[test]
fn a_part_follows_the_creatures_own_index_order() {
    let Some(art) = composed("two", "22223333", "333.....") else {
        return;
    };
    let art = art.expect("composes");
    let capped: Vec<u8> = (0..8).map(|x| index_at(&art, &[0, 1], x)).collect();
    assert_eq!(capped, [3, 3, 3, 2, 3, 3, 3, 3]);
}

/// A cap in a shade the creature's sheet does not use draws in that
/// shade (refused under question 782 (a), which had no index for it).
#[test]
fn a_part_may_paint_a_shade_the_creature_does_not_use() {
    let Some(art) = composed("missing", "11113333", "22......") else {
        return;
    };
    let art = art.expect("composes");
    let capped: Vec<u8> = (0..8).map(|x| index_at(&art, &[0, 1], x)).collect();
    assert_eq!(capped, [2, 2, 1, 1, 3, 3, 3, 3]);
}

/// A plain sprite's converted data holds its shades, and its OBP is
/// `$E4`, the one both executors draw through.
#[test]
fn a_plain_sheets_indices_are_its_shades() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("plain");
    fs::write(dir.join("lead.pixels"), pixels(8, "22.23333")).unwrap();
    let parses = vec![ldh_syntax::check("g.ldh", PLAIN)];
    let checked = ldh_check::check(&parses);
    let program = checked.runnable().expect("accepted");
    let plan = ldh_assets::plan(program, &dir);
    let art = ldh_assets::convert(&gbcli, &plan, &dir.join("work")).expect("converts");
    let image = &art.images["lead"];
    assert_eq!(image.asset.obp, Some(0xE4));
    let row: Vec<u8> = (0..8).map(|x| image.pixel(0, x, 0)).collect();
    assert_eq!(row, [2, 2, 0, 2, 3, 3, 3, 3]);
}

const PLAIN: &str = "game G { target: dmg, edition: 1 }
sprite lead 8x16 from \"lead.pixels\" (rest)
scene S {
  wait 1
}
start S
";

/// The conversion's refusal of `src` whose sheets are `files`, as
/// ldh-assets reports it; None without gbcli.
fn refused(name: &str, src: &str, files: &[(&str, String)]) -> Option<String> {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = scratch(name);
    for (file, text) in files {
        fs::write(dir.join(file), text).unwrap();
    }
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let program = checked.runnable().expect("accepted");
    let plan = ldh_assets::plan(program, &dir);
    let e = ldh_assets::convert(&gbcli, &plan, &dir.join("work")).expect_err("refused");
    Some(format!("{e:?}"))
}

/// Pixel text of `width` x 16 whose every row is `row`, `0` an opaque
/// white beside the grays.
fn with_white(width: u32, row: &str) -> String {
    pixels(width, row).replace("color . clear\n", "color . clear\ncolor 0 #ffffff\n")
}

/// A plain sprite that paints opaque white is refused, naming it: index 0
/// is clear, so no index shows white under OBP `$E4`.
#[test]
fn a_sprite_painting_opaque_white_is_refused() {
    let Some(e) = refused(
        "white",
        PLAIN,
        &[("lead.pixels", with_white(8, "0011..33"))],
    ) else {
        return;
    };
    assert!(e.contains("OpaqueWhite") && e.contains("lead"), "{e}");
}

/// So is a part sheet that paints it, naming the part's sheet.
#[test]
fn a_part_painting_opaque_white_is_refused() {
    let Some(e) = refused(
        "white-part",
        SRC,
        &[
            ("lead.pixels", pixels(8, "11223333")),
            ("hat.pixels", with_white(16, "........00......")),
        ],
    ) else {
        return;
    };
    assert!(e.contains("OpaqueWhite") && e.contains("lead.hat"), "{e}");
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
