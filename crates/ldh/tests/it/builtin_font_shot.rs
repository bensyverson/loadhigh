//! `ldh run --shot` of a game that names no font draws ldh-std's built-in
//! font (04 ▸ Which font), warns of nothing, and still warns of a
//! character the built-in font lacks. The shot needs gbcli (`LDH_GBCLI`);
//! without one the tests say so and pass.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;
use crate::unit_png::decode;

fn shot(case: &str, text: &str) -> Option<(Output, Vec<u8>)> {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("builtin-font-shot")
        .join(case);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("g.ldh"),
        format!(
            "game G {{ target: dmg, edition: 1 }}\nscene S {{\n  text \"{text}\" at (0, 0)\n  wait 99\n}}\nstart S\n"
        ),
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["run", "g.ldh", "--logic-ticks", "2", "--shot", "out.png"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &gbcli)
        .output()
        .expect("the ldh binary runs");
    let (_, _, s) = decode(&fs::read(dir.join("out.png")).unwrap());
    Some((o, s))
}

fn said(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn a_game_with_no_font_shows_the_built_in_glyphs_and_no_warning() {
    let Some((o, s)) = shot("plain", "HI") else {
        return;
    };
    assert_eq!(o.status.code(), Some(0), "{}", said(&o));
    assert!(!said(&o).contains("blank"), "{}", said(&o));
    // H's picture: row 3 is #####, rows 0 to 2 and 4 to 6 are #...#.
    let row = |y: usize| -> Vec<u8> { (0..8).map(|x| s[y * 160 + x]).collect() };
    assert_eq!(row(3), [3, 3, 3, 3, 3, 0, 0, 0]);
    assert_eq!(row(0), [3, 0, 0, 0, 3, 0, 0, 0]);
    assert_eq!(row(7), [0; 8]);
}

#[test]
fn a_character_the_built_in_font_lacks_is_still_warned_of() {
    let Some((o, _)) = shot("lacks", "H\\u{e9}") else {
        return;
    };
    assert_eq!(o.status.code(), Some(0), "{}", said(&o));
    assert!(said(&o).contains("\u{e9}"), "{}", said(&o));
    assert!(said(&o).contains("blank"), "{}", said(&o));
}
