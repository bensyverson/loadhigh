//! ldh-assets' plan: a game's sprite, tileset and fixed-font declarations
//! as gbcli's own manifest (09 ▸ Shared types across the seam), each file
//! resolved against the game's folder, a declaration without `from` at
//! `assets/<kind>/<name>`. The plan reads the typed AST alone (rulings ▸
//! Eighty-eighth round 14, question 541): the path, the sprite's size and
//! its target sheets are the elaborator's.

use std::path::Path;

use gbcli_protocol::{ManifestFont, ManifestImage, ObjectSize};
use ldh_assets::Pad;

const SRC: &str = "game G { target: dmg, edition: 1 }
sprite shot 8x8 (fly)
sprite hero 16x16 from \"art/hero.png\" dmg \"art/hero.dmg.png\" (idle, run)
tiles ts (empty, wall, water, water2)
animtiles waves (water, water2) every 8
picture title 160x144 from \"assets/bg/title.png\"
font main fixed from \"assets/fonts/main.yaff\"
font talk variable from \"assets/fonts/talk.yaff\"
scene S {
  wait 1
}
start S
";

pub(crate) fn plan_of(src: &str, root: &str) -> ldh_assets::Plan {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    ldh_assets::plan(checked.runnable().expect("accepted"), Path::new(root))
}

fn plan() -> ldh_assets::Plan {
    plan_of(SRC, "game")
}

#[test]
fn sprites_and_tilesets_become_manifest_images_named_by_their_sizes() {
    let p = plan();
    // In declaration order, not the typed AST's name order.
    assert_eq!(
        p.manifest.images,
        vec![
            // Its frames padded to 8x16, the one object size (question
            // 565): the name gives gbcli the padded frame.
            ManifestImage {
                image: "sprites/shot.8x16.png".into(),
                file: "game/assets/sprites/shot.png".into(),
                dmg: None,
                resident: true,
            },
            ManifestImage {
                image: "sprites/hero.16x16.png".into(),
                file: "game/art/hero.png".into(),
                dmg: Some("game/art/hero.dmg.png".into()),
                resident: true,
            },
            ManifestImage {
                image: "tiles/ts.png".into(),
                file: "game/assets/tiles/ts.png".into(),
                dmg: None,
                resident: true,
            },
            // A picture is a background (Revision 875; patterns.md Errata
            // 260): `blit` draws its converted tiles on both executors.
            ManifestImage {
                image: "bg/title.png".into(),
                file: "game/assets/bg/title.png".into(),
                dmg: None,
                resident: true,
            },
        ]
    );
    // An `animtiles` (a tileset's kinds) is no image of its own here.
    let names: Vec<&str> = p.images.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["shot", "hero", "ts", "title"]);
}

/// Edition 1 has one object size, 8x16 (R14; rulings ▸ Eighty-ninth round
/// 3, question 565 (a)): the manifest says so, and a sheet whose frame
/// height is a multiple of 8 but not 16 converts with each frame padded
/// by clear rows to the next multiple of 16.
#[test]
fn every_sheet_converts_as_8x16_objects_its_short_frames_padded() {
    let src = "game G { target: dmg, edition: 1 }
sprite dot 8x8 (a)
sprite lift 24x8 (a)
sprite boss 16x24 (a)
sprite tall 8x16 (a)
tiles ts (empty)
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    assert_eq!(p.manifest.objects, Some(ObjectSize::Tall));
    let sent: Vec<&str> = p.manifest.images.iter().map(|i| i.image.as_str()).collect();
    assert_eq!(
        sent,
        [
            "sprites/dot.8x16.png",
            "sprites/lift.24x16.png",
            "sprites/boss.16x32.png",
            "sprites/tall.8x16.png",
            "tiles/ts.png",
        ]
    );
    let pad = |width, height, padded| {
        Some(Pad {
            width,
            height,
            padded,
        })
    };
    let pads: Vec<Option<Pad>> = p.images.iter().map(|i| i.pad).collect();
    assert_eq!(
        pads,
        [pad(8, 8, 16), pad(24, 8, 16), pad(16, 24, 32), None, None]
    );
}

/// gbcli names an image's or font's labels after the name the manifest
/// gives it (words between `_` and `-`, each capitalized), refuses two of
/// one label, images and fonts alike, and a name not starting with a
/// letter; so each declaration is sent a name of its own (rulings ▸
/// Eighty-ninth round 3, question 564 (a)): its letters and digits in
/// lower case, a number added where an earlier one took it.
#[test]
fn each_declaration_is_sent_a_label_safe_name_of_its_own() {
    let src = "game G { target: dmg, edition: 1 }
sprite hero_a 8x16 (a)
sprite heroA 8x16 (a)
sprite Hero 8x16 (a)
sprite hero 8x16 (a)
sprite _hero 8x16 (a)
tiles hero2 (empty)
font heroa3 fixed
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    let sent: Vec<&str> = p
        .manifest
        .images
        .iter()
        .map(|i| i.image.as_str())
        .chain(p.manifest.fonts.iter().map(|f| f.font.as_str()))
        .collect();
    assert_eq!(
        sent,
        [
            "sprites/heroa.8x16.png",
            "sprites/heroa2.8x16.png",
            "sprites/hero.8x16.png",
            "sprites/hero2.8x16.png",
            "sprites/hero3.8x16.png",
            "tiles/hero22.png",
            "fonts/heroa3.yaff",
        ]
    );
    // Each still reads its declaration's own file, and maps back to it.
    assert_eq!(p.manifest.images[0].file, "game/assets/sprites/hero_a.png");
    assert_eq!(p.manifest.images[4].file, "game/assets/sprites/_hero.png");
    let names: Vec<&str> = p.images.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["hero_a", "heroA", "Hero", "hero", "_hero", "hero2"]);
    assert_eq!(p.fonts, ["heroa3"]);
    let stems: Vec<&str> = p.images.iter().map(|i| i.stem.as_str()).collect();
    assert_eq!(stems[..2], ["heroa", "heroa2"]);
}

/// The names sent are one lower-case word each, a letter then letters and
/// digits, and never repeat, so no two declarations' labels can meet,
/// whatever gbcli adds after them: a label's own letters are lower case
/// after its first, and every suffix gbcli adds starts upper case or `_`.
#[test]
fn the_names_sent_are_one_lower_case_word_each_and_distinct() {
    let src = "game G { target: dmg, edition: 1 }
sprite x_1 8x16 (a)
sprite X1 8x16 (a)
sprite x1 8x16 (a)
sprite _1x 8x16 (a)
sprite x12 8x16 (a)
tiles x_1_2 (empty)
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    let stems: Vec<&str> = p.images.iter().map(|i| i.stem.as_str()).collect();
    for s in &stems {
        let mut c = s.chars();
        assert!(c.next().is_some_and(|f| f.is_ascii_lowercase()), "{s}");
        assert!(
            c.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()),
            "{s}"
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    assert!(stems.iter().all(|s| seen.insert(*s)), "{stems:?}");
}

/// A variable font is sent too since leaf Wd6vYo: its glyphs' widths and
/// rows are what a text in it is laid out and drawn by.
#[test]
fn a_fixed_font_and_a_variable_one_are_manifest_fonts() {
    let p = plan();
    assert_eq!(
        p.manifest.fonts,
        vec![
            ManifestFont {
                font: "fonts/main.yaff".into(),
                file: "game/assets/fonts/main.yaff".into(),
            },
            ManifestFont {
                font: "fonts/talk.yaff".into(),
                file: "game/assets/fonts/talk.yaff".into(),
            }
        ]
    );
    assert_eq!(p.fonts, ["main", "talk"]);
}

#[test]
fn songs_are_planned_in_declaration_order_by_from_or_by_convention() {
    let src = "game G { target: dmg, edition: 1 }
song zed
song amp from \"music/amp.txt\"
song mid
scene S {
  wait 1
}
start S
";
    let p = plan_of(src, "game");
    let got: Vec<_> = p.songs.iter().map(|s| (s.name.as_str(), &s.file)).collect();
    let conventional = |name: &str| {
        ldh_assets::SongFile::Conventional([
            format!("game/assets/song/{name}.uge"),
            format!("game/assets/song/{name}.song"),
        ])
    };
    let amp = ldh_assets::SongFile::Named("game/music/amp.txt".into());
    let (zed, mid) = (conventional("zed"), conventional("mid"));
    assert_eq!(got, [("zed", &zed), ("amp", &amp), ("mid", &mid)]);
    assert!(
        p.is_empty(),
        "songs are no art: nothing for gbcli's `assets`"
    );
}

#[test]
fn a_game_without_assets_plans_nothing() {
    let src = "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n";
    assert!(plan_of(src, ".").is_empty());
}
