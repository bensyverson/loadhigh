//! ldh-assets' plan: a game's sprite, tileset and fixed-font declarations
//! as gbcli's own manifest (09 ▸ Shared types across the seam), each file
//! resolved against the game's folder, a declaration without `from` at
//! `assets/<kind>/<name>`.

use std::path::Path;

use gbcli_protocol::{ManifestFont, ManifestImage};

const SRC: &str = "game G { target: dmg, edition: 1 }
sprite hero 16x16 from \"art/hero.png\" dmg \"art/hero.dmg.png\" (idle, run)
sprite shot 8x8 (fly)
tiles ts (empty, wall)
font main fixed from \"assets/fonts/main.yaff\"
font talk variable from \"assets/fonts/talk.yaff\"
scene S {
  wait 1
}
start S
";

fn plan() -> ldh_assets::Plan {
    let parses = vec![ldh_syntax::check("g.ldh", SRC)];
    ldh_assets::plan(&parses, Path::new("game"))
}

#[test]
fn sprites_and_tilesets_become_manifest_images_named_by_their_sizes() {
    let p = plan();
    assert_eq!(
        p.manifest.images,
        vec![
            ManifestImage {
                image: "sprites/hero.16x16.png".into(),
                file: "game/art/hero.png".into(),
                dmg: Some("game/art/hero.dmg.png".into()),
            },
            ManifestImage {
                image: "sprites/shot.8x8.png".into(),
                file: "game/assets/sprites/shot.png".into(),
                dmg: None,
            },
            ManifestImage {
                image: "tiles/ts.png".into(),
                file: "game/assets/tiles/ts.png".into(),
                dmg: None,
            },
        ]
    );
    assert_eq!(p.images, ["hero", "shot", "ts"]);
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
    let parses = vec![ldh_syntax::check(
        "g.ldh",
        "game G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n",
    )];
    assert!(ldh_assets::plan(&parses, Path::new(".")).is_empty());
}
