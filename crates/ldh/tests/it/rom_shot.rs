//! `ldh run --on rom --shot FILE` (07 Revision 1870; leaf OESdXA): the
//! built ROM played for some logic ticks under the keys, and the screen it
//! shows written as a PNG, a canvas included, which the interpreter's
//! `--shot` draws blank. Also what `ldh build` does about its `build/`
//! folder (a `.gitignore` of its own) and what `ldh run` says when a
//! game that stamps cannot find gbcli. Cases that run a ROM need gbcli
//! (`LDH_GBCLI`); without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1 }
canvas pad 32x32
scene S {
  cut { blit(pad, 2, 2) }
  loop {
    if pressed.a { fill(pad, 3) }
    yield
  }
}
start S
";

fn scratch(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rom-shot")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/sprites")).unwrap();
    fs::write(dir.join("g.ldh"), source).unwrap();
    dir
}

struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// `bin` is gbcli; None names a path that does not exist.
fn ldh(dir: &Path, bin: Option<&Path>, args: &[&str]) -> Ran {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env(
            "LDH_GBCLI",
            bin.map_or_else(|| PathBuf::from("/nonexistent/gbcli"), Path::to_owned),
        )
        .output()
        .unwrap();
    Ran {
        code: o.status.code(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn png(dir: &Path, name: &str) -> Vec<u8> {
    let bytes = fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{name} is a PNG");
    bytes
}

/// The fingerprint a run's text prints after "pixels".
fn pixels(stdout: &str) -> String {
    stdout
        .split("pixels ")
        .nth(1)
        .unwrap_or_else(|| panic!("no fingerprint in {stdout}"))
        .trim()
        .to_owned()
}

#[test]
fn a_rom_shot_shows_the_canvas_the_keys_drew() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("canvas", GAME);
    let quiet = ldh(
        &dir,
        Some(&bin),
        &[
            "run",
            "g.ldh",
            "--on",
            "rom",
            "--logic-ticks",
            "20",
            "--shot",
            "quiet.png",
        ],
    );
    assert_eq!(quiet.code, Some(0), "{}{}", quiet.stdout, quiet.stderr);
    assert!(
        quiet.stdout.contains("shot quiet.png: 160x144"),
        "{}",
        quiet.stdout
    );
    let drawn = ldh(
        &dir,
        Some(&bin),
        &[
            "run",
            "g.ldh",
            "--on",
            "rom",
            "--logic-ticks",
            "20",
            "--keys",
            "A@3",
            "--keys",
            "-A@4",
            "--shot",
            "drawn.png",
        ],
    );
    assert_eq!(drawn.code, Some(0), "{}{}", drawn.stdout, drawn.stderr);
    png(&dir, "quiet.png");
    png(&dir, "drawn.png");
    assert_ne!(
        pixels(&quiet.stdout),
        pixels(&drawn.stdout),
        "the filled canvas is not on the ROM's screen"
    );
    // The same run twice shows the same screen: the fingerprint is a
    // fact of the picture, not of the file.
    let again = ldh(
        &dir,
        Some(&bin),
        &[
            "run",
            "g.ldh",
            "--on",
            "rom",
            "--logic-ticks",
            "20",
            "--shot",
            "again.png",
        ],
    );
    assert_eq!(pixels(&quiet.stdout), pixels(&again.stdout));
}

#[test]
fn a_rom_shot_leaves_no_build_folder_behind() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("clean", GAME);
    let r = ldh(
        &dir,
        Some(&bin),
        &[
            "run",
            "g.ldh",
            "--on",
            "rom",
            "--logic-ticks",
            "4",
            "--shot",
            "s.png",
        ],
    );
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
    assert!(!dir.join("build").exists(), "the run wrote build/");
}

#[test]
fn json_names_the_shot() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("json", GAME);
    let r = ldh(
        &dir,
        Some(&bin),
        &[
            "run",
            "g.ldh",
            "--on",
            "rom",
            "--logic-ticks",
            "4",
            "--shot",
            "s.png",
            "--json",
        ],
    );
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
    assert!(
        r.stdout
            .contains(r#""shot":{"file":"s.png","width":160,"height":144,"pixels":"#),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains(r#""on":"rom""#), "{}", r.stdout);
}

#[test]
fn on_rom_without_a_shot_is_refused() {
    let dir = scratch("noshot", GAME);
    let r = ldh(&dir, None, &["run", "g.ldh", "--on", "rom"]);
    assert_eq!(r.code, Some(2), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("--shot"), "{}", r.stderr);
}

#[test]
fn flags_that_read_the_interpreter_are_refused_on_rom() {
    let dir = scratch("flags", GAME);
    for flag in [
        &["--trace", "t.jsonl"][..],
        &["--state"],
        &["--scene", "S"],
        &["--rand-seed", "3"],
        &["--allow-debug"],
        &["--step-budget", "9"],
    ] {
        let mut args = vec!["run", "g.ldh", "--on", "rom", "--shot", "s.png"];
        args.extend_from_slice(flag);
        let r = ldh(&dir, None, &args);
        assert_eq!(r.code, Some(2), "{flag:?}: {}{}", r.stdout, r.stderr);
        assert!(r.stderr.contains(flag[0]), "{flag:?}: {}", r.stderr);
        assert!(r.stderr.contains("--on rom"), "{flag:?}: {}", r.stderr);
    }
}

#[test]
fn on_takes_interp_or_rom_and_trace_has_no_on() {
    let dir = scratch("words", GAME);
    let r = ldh(&dir, None, &["run", "g.ldh", "--on", "both"]);
    assert_eq!(r.code, Some(2), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("interp or rom"), "{}", r.stderr);
    let r = ldh(
        &dir,
        None,
        &["trace", "g.ldh", "--logic-ticks", "1", "--on", "rom"],
    );
    assert_eq!(r.code, Some(2), "{}{}", r.stdout, r.stderr);
    // The default is the interpreter, as before, and needs no gbcli.
    let r = ldh(
        &dir,
        None,
        &["run", "g.ldh", "--on", "interp", "--logic-ticks", "2"],
    );
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
}

#[test]
fn a_game_with_errors_does_not_build_for_a_shot() {
    let dir = scratch(
        "errors",
        "game G { target: dmg, edition: 1 }\nscene S { nosuch = 1 }\nstart S\n",
    );
    let r = ldh(
        &dir,
        None,
        &["run", "g.ldh", "--on", "rom", "--shot", "s.png"],
    );
    assert_eq!(r.code, Some(4), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("check_failed"), "{}", r.stderr);
}

#[test]
fn a_missing_gbcli_is_toolchain_missing() {
    let dir = scratch("nogbcli", GAME);
    let r = ldh(
        &dir,
        None,
        &["run", "g.ldh", "--on", "rom", "--shot", "s.png"],
    );
    assert_eq!(r.code, Some(5), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("toolchain_missing"), "{}", r.stderr);
}

#[test]
fn a_stamp_without_gbcli_says_why_the_run_needs_it() {
    let dir = scratch(
        "stamp",
        "game G { target: dmg, edition: 1 }\ncanvas pad 16x16\nsprite ball 8x8 (dot)\nscene S {\n  stamp(pad, ball, 0, 4, 4)\n  loop { yield }\n}\nstart S\n",
    );
    fs::write(dir.join("assets/sprites/ball.png"), b"").unwrap();
    let r = ldh(&dir, None, &["run", "g.ldh", "--logic-ticks", "2"]);
    assert_eq!(r.code, Some(5), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("toolchain_missing"), "{}", r.stderr);
    assert!(
        r.stderr
            .contains("a game that stamps a sprite onto a canvas needs gbcli to run"),
        "{}",
        r.stderr
    );
}

#[test]
fn build_writes_a_gitignore_inside_its_default_folder() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("ignore", GAME);
    let r = ldh(&dir, Some(&bin), &["build", "g.ldh"]);
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
    assert_eq!(
        fs::read_to_string(dir.join("build/.gitignore")).unwrap(),
        "*\n"
    );
}

#[test]
fn build_leaves_a_gitignore_that_is_already_there() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("keep", GAME);
    fs::create_dir_all(dir.join("build")).unwrap();
    fs::write(dir.join("build/.gitignore"), "mine\n").unwrap();
    let r = ldh(&dir, Some(&bin), &["build", "g.ldh"]);
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
    assert_eq!(
        fs::read_to_string(dir.join("build/.gitignore")).unwrap(),
        "mine\n"
    );
}

#[test]
fn build_with_out_writes_no_gitignore() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("out", GAME);
    let r = ldh(
        &dir,
        Some(&bin),
        &["build", "g.ldh", "--out", "elsewhere/g.gb"],
    );
    assert_eq!(r.code, Some(0), "{}{}", r.stdout, r.stderr);
    assert!(dir.join("elsewhere/g.gb").is_file());
    assert!(!dir.join("elsewhere/.gitignore").exists());
    assert!(!dir.join("build").exists());
}
