//! Review rv102's probes of `ldh run --shot`, red where the shot differs
//! from what the cartridge would show. They need gbcli (`LDH_GBCLI`, else
//! a sibling checkout's debug build); without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::unit_png::decode;

pub(crate) fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// A font whose `H` and `I` are each a solid block of ink.
const SOLID: &str = "name: solid

'H':
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@

'I':
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
    @@@@@@@@
";

/// Two fixed fonts declared out of name order, `zeta` (solid glyphs, the
/// game's font) before `alpha` (shot_game's outline glyphs). gbcli
/// answers a manifest's fonts in the manifest's order (gbcli
/// crates/build/src/images/input.rs ▸ manifest keeps `m.fonts`' order;
/// fonts.rs ▸ convert pushes in input order; only a project's
/// `assets/fonts/` is sorted, fonts.rs:82), but ldh-assets' convert sorts
/// the plan's fonts by name before zipping them with the answer, so
/// `zeta` gets `alpha`'s glyphs: the shot draws the wrong text.
#[test]
fn rv102_two_fonts_declared_out_of_name_order_draw_the_games_own_font() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv102")
        .join("fonts");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("f")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game/assets/fonts/main.yaff"),
        dir.join("f/alpha.yaff"),
    )
    .unwrap();
    fs::write(dir.join("f/zeta.yaff"), SOLID).unwrap();
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1, font: zeta }
font zeta fixed from \"f/zeta.yaff\"
font alpha fixed from \"f/alpha.yaff\"
scene S {
  hud bottom 1
  text \"HI\" at (0, 17)
  wait 99
}
start S
",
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
    let (w, _, s) = decode(&fs::read(dir.join("out.png")).unwrap());
    assert_eq!(w, 160);
    // `zeta`'s H is solid, so row 136 (H's top row) is ink across 0..8;
    // `alpha`'s H's top row is `@......@`.
    let row: Vec<u8> = (0..8).map(|x| s[136 * 160 + x]).collect();
    assert_eq!(row, [3; 8], "the game's font is zeta, whose H is solid");
}
