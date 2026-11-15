//! ldh-assets' plan: a game's sprite, tileset and fixed-font declarations
//! as gbcli's own manifest (09 ▸ Shared types across the seam), each file
//! resolved against the game's folder, a declaration without `from` at
//! `assets/<kind>/<name>`. The plan reads the typed AST alone (rulings ▸
//! Eighty-eighth round 14, question 541): the path, the sprite's size and
//! its target sheets are the elaborator's.

use std::path::Path;

use gbcli_protocol::{ManifestFont, ManifestImage};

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

fn plan_of(src: &str, root: &str) -> ldh_assets::Plan {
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
            ManifestImage {
                image: "sprites/shot.8x8.png".into(),
                file: "game/assets/sprites/shot.png".into(),
                dmg: None,
            },
            ManifestImage {
                image: "sprites/hero.16x16.png".into(),
                file: "game/art/hero.png".into(),
                dmg: Some("game/art/hero.dmg.png".into()),
            },
            ManifestImage {
                image: "tiles/ts.png".into(),
                file: "game/assets/tiles/ts.png".into(),
                dmg: None,
            },
        ]
    );
    // An `animtiles` (a tileset's kinds) and a picture are no image of
    // their own here.
    assert_eq!(p.images, ["shot", "hero", "ts"]);
}

#[test]
fn a_fixed_font_is_a_manifest_font_and_a_variable_one_is_left_out() {
    let p = plan();
    assert_eq!(
        p.manifest.fonts,
        vec![ManifestFont {
            font: "fonts/main.yaff".into(),
            file: "game/assets/fonts/main.yaff".into(),
        }]
    );
    assert_eq!(p.fonts, ["main"]);
}

#[test]
fn a_game_without_assets_plans_nothing() {
    let src = "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n";
    assert!(plan_of(src, ".").is_empty());
}
