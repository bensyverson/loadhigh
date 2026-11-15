//! Review rv102's suspected S2: gbcli names an image's labels after its
//! manifest name (gbcli crates/build/src/images/find.rs ▸ `stems`: words
//! between `_` and `-`, each capitalized) and refuses two images of one
//! label (find.rs ▸ `collisions`), and ldh-assets names each image after
//! its declaration, so two declarations the checker accepts whose names
//! differ only in an underscore or a first letter's case fail the shot.
//! Fixed by rulings ▸ Eighty-ninth round 3 (question 564 (a)): ldh-assets
//! sends gbcli a label-safe name of its own for each declaration.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `ldh run --shot` of `src` (as `g.ldh`) in a fresh folder `name`.
fn shoot(name: &str, src: &str, gbcli: &Path) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv102")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["run", "g.ldh", "--logic-ticks", "2", "--shot", "out.png"])
        .current_dir(&dir)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// The ruling's other two cases, `Hero` beside `hero` and a name starting
/// with `_`, and a font whose label would meet a sprite's (`hero_f` and
/// `heroF`, both `HeroF`): gbcli refuses an image and a font of one label
/// too.
#[test]
fn sprites_named_by_case_or_underscore_and_a_font_beside_them_still_shoot() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game/assets");
    let hero = art.join("sprites/hero.png");
    let font = art.join("fonts/main.yaff");
    let (hero, font) = (hero.display(), font.display());
    shoot(
        "case",
        &format!(
            "game G {{ target: dmg, edition: 1, font: hero_f }}
sprite Hero 8x16 from \"{hero}\" (stand)
sprite hero 8x16 from \"{hero}\" (stand)
sprite _hero 8x16 from \"{hero}\" (stand)
sprite heroF 8x16 from \"{hero}\" (stand)
font hero_f fixed from \"{font}\"
scene S {{
  wait 99
}}
start S
"
        ),
        &gbcli,
    );
}

#[test]
fn rv102_two_sprites_whose_labels_collide_still_shoot() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv102")
        .join("labels");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let hero =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game/assets/sprites/hero.png");
    let hero = hero.display();
    fs::write(
        dir.join("g.ldh"),
        format!(
            "game G {{ target: dmg, edition: 1 }}
sprite hero_a 8x16 from \"{hero}\" (stand)
sprite heroA 8x16 from \"{hero}\" (stand)
scene S {{
  wait 99
}}
start S
"
        ),
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["run", "g.ldh", "--logic-ticks", "2", "--shot", "out.png"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &gbcli)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}
