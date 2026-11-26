//! `stamp` at the CLI (04 §7 ▸ Canvases, Revision 1860; leaf bclJUH):
//! `ldh run`, `ldh trace` and `ldh test` convert the game's sprite art
//! when the program stamps and hand the interpreter its sheets, so the
//! stamp draws; a program that does not stamp converts nothing (and needs
//! no gbcli); `ldh test --on both` judges the stamped canvas on the ROM.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1 }
canvas pad 16x16
sprite ball 8x8 (dot)
var seen: u8 = 9
scene S {
  stamp(pad, ball, 0, 4, 4)
  seen = ink_at(pad, 7, 7)
  loop { yield }
}
start S
";

fn scratch(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("canvas-stamp-cli")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/sprites")).unwrap();
    fs::write(dir.join("g.ldh"), source).unwrap();
    let ball = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/programs/assets/sprites/ball.png");
    fs::copy(ball, dir.join("assets/sprites/ball.png")).unwrap();
    dir
}

/// The exit code and everything printed; `bin` is gbcli, None for a run
/// that must not need it (LDH_GBCLI then names a path that does not exist).
fn ldh(dir: &Path, bin: Option<&Path>, args: &[&str]) -> (Option<i32>, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir);
    c.env(
        "LDH_GBCLI",
        bin.map_or_else(|| PathBuf::from("/nonexistent/gbcli"), Path::to_owned),
    );
    let o = c.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), text)
}

#[test]
fn ldh_run_and_trace_convert_the_art_and_stamp() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("trace", GAME);
    let (code, text) = ldh(&dir, Some(&bin), &["run", "g.ldh", "--logic-ticks", "2"]);
    assert_eq!(code, Some(0), "{text}");
    let (code, stamped) = ldh(&dir, Some(&bin), &["trace", "g.ldh", "--logic-ticks", "1"]);
    assert_eq!(code, Some(0), "{stamped}");
    // The same program without the stamp: a different checksum.
    fs::write(
        dir.join("g.ldh"),
        GAME.replace("stamp(pad, ball, 0, 4, 4)", ""),
    )
    .unwrap();
    let (code, blank) = ldh(&dir, Some(&bin), &["trace", "g.ldh", "--logic-ticks", "1"]);
    assert_eq!(code, Some(0), "{blank}");
    let sum = |t: &str| {
        t.split(r#""sum": "#)
            .nth(1)
            .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
            .unwrap_or_default()
            .to_owned()
    };
    assert!(!sum(&stamped).is_empty() && !sum(&blank).is_empty());
    assert_ne!(
        sum(&stamped),
        sum(&blank),
        "the stamp drew nothing:\n{stamped}"
    );
}

#[test]
fn a_program_that_does_not_stamp_converts_no_art() {
    let dir = scratch(
        "no-stamp",
        "game G { target: dmg, edition: 1 }\ncanvas pad 16x16\nsprite ball 8x8 (dot)\nscene S {\n  plot(pad, 1, 1, 3)\n  loop { yield }\n}\nstart S\n",
    );
    // No gbcli at all: a run that converted the art would fail.
    let (code, text) = ldh(&dir, None, &["run", "g.ldh", "--logic-ticks", "2"]);
    assert_eq!(code, Some(0), "{text}");
}

#[test]
fn ldh_test_on_both_judges_a_stamped_canvas() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let source = format!(
        "{GAME}test Stamps \"a stamp lands on both machines\" {{\n  tick 3\n  expect pad.pending == false\n  expect ink_at(pad, 7, 7) == seen\n}}\n"
    );
    let dir = scratch("both", &source);
    let (code, text) = ldh(&dir, Some(&bin), &["test", "g.ldh", "--on", "both"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("interp: pass, rom: pass"), "{text}");
}

/// A sprite held in a place is D-STAMP-SPRITE-HANDLE in every verb that
/// checks, before anything converts art or builds (no gbcli is given): the
/// interpreter used to draw it and the build to refuse it late.
#[test]
fn a_stamp_of_a_held_sprite_is_refused_by_every_verb_before_any_art_or_build() {
    let held = GAME.replace(
        "stamp(pad, ball, 0, 4, 4)",
        "let s = ball\n  stamp(pad, s, 0, 4, 4)",
    );
    let source =
        format!("{held}test Stamps \"a held sprite\" {{\n  tick 1\n  expect seen == 3\n}}\n");
    let dir = scratch("held", &source);
    for args in [
        &["check", "g.ldh"][..],
        &["run", "g.ldh", "--logic-ticks", "1"],
        &["trace", "g.ldh", "--logic-ticks", "1"],
        &["test", "g.ldh"],
        &["test", "g.ldh", "--on", "both"],
        &["build", "g.ldh"],
    ] {
        let (code, text) = ldh(&dir, None, args);
        // `check` reports it (exit 1); the other verbs refuse the program
        // as one that does not check (exit 4), never as unsupported (5).
        let want = if args[0] == "check" { 1 } else { 4 };
        assert_eq!(code, Some(want), "{args:?}: {text}");
        assert!(text.contains("D-STAMP-SPRITE-HANDLE"), "{args:?}: {text}");
        assert!(!text.contains("unsupported"), "{args:?}: {text}");
    }
    let (_, text) = ldh(&dir, None, &["check", "g.ldh"]);
    assert!(text.contains("name the sprite at the call"), "{text}");
}
