//! Review rv210's probes: `ldh check`'s missing-font report (21d64b7e,
//! crates/ldh/src/check_fonts.rs) and the interpreter's D-NO-RETURN stop
//! behind a program `ldh check` accepts (53d36b0e).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv210")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    d
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

const TALK: &str = "name: talk\n\n'H':\n    @@....@@\n    @@....@@\n    @@....@@\n    @@@@@@@@\n    @@....@@\n    @@....@@\n    @@....@@\n    ........\n";

/// A font named by `from` whose file is absent: reported at its
/// declaration, naming the written path.
#[test]
fn an_absent_font_named_by_from_is_reported_with_its_path() {
    let Some(bin) = gbcli() else { return };
    let d = dir("from");
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed from \"art/talky.yaff\"\nscene S {\n  text \"H\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("D-ASSET-MISSING"), "{out}");
    assert!(out.contains("art/talky.yaff"), "{out}");
    assert!(out.contains("f.ldh:2:"), "{out}");
}

/// A variable font and a fixed font, both absent, declared in a second file
/// of a folder game: two reports, both in that file, exit 1.
#[test]
fn two_absent_fonts_in_a_second_file_are_each_reported() {
    let Some(bin) = gbcli() else { return };
    let d = dir("two");
    std::fs::write(
        d.join("a.ldh"),
        "scene S {\n  text \"H\" at (0, 0) on bg font box\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    std::fs::write(
        d.join("b.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk variable\nfont box fixed\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, &["check", "."]);
    assert_eq!(code, Some(1), "{out}");
    assert_eq!(out.matches("D-ASSET-MISSING").count(), 2, "{out}");
    assert_eq!(out.matches("b.ldh:").count(), 2, "{out}");
}

/// `assets/` a symlink to a folder that holds the font: found.
#[test]
fn a_symlinked_assets_folder_is_followed() {
    let Some(bin) = gbcli() else { return };
    let d = dir("symlink");
    std::fs::remove_dir_all(d.join("assets")).unwrap();
    let real = d.join("real/fonts");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("talk.yaff"), TALK).unwrap();
    std::os::unix::fs::symlink(d.join("real"), d.join("assets")).unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"H\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

/// A dangling symlink as the font file: a diagnostic, not a tool error.
#[test]
fn a_dangling_font_symlink_is_d_asset_missing() {
    let Some(bin) = gbcli() else { return };
    let d = dir("dangling");
    std::os::unix::fs::symlink(d.join("nowhere.yaff"), d.join("assets/fonts/talk.yaff")).unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"H\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("D-ASSET-MISSING"), "{out}");
}

/// A folder where the font file should be: a diagnostic, not gbcli's io
/// error (SUSPECTED: `Path::exists` is true of a folder).
#[test]
#[ignore = "red probe: rv210 F5"]
fn a_folder_in_place_of_the_font_file_is_a_diagnostic() {
    let Some(bin) = gbcli() else { return };
    let d = dir("folderfont");
    std::fs::create_dir_all(d.join("assets/fonts/talk.yaff")).unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"H\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
}

/// The word `font` only in a comment: the prefilter passes, the typed
/// AST has no font, and nothing is converted (no gbcli needed).
#[test]
fn font_only_in_a_comment_needs_no_gbcli() {
    let d = dir("comment");
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\n// no font yet\nscene S {\n  text \"H\" at (0, 0) on bg\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, Path::new("/nonexistent/gbcli"), &["check", "f.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

// ---- the interpreter's stop behind an accepted program ---------------------

/// Question 983 (a) exempts a callable with a may-stop call anywhere in
/// it, and F1 shows the counted-loop reading exempts the whole callable
/// too; either way `ldh check` accepts a program that `ldh run` then
/// stops as a checker defect (NO_RETURN). The first is documented (983
/// (a)); the second is not.
#[test]
#[ignore = "red probe: rv210 F2"]
fn ldh_run_of_a_checked_program_never_reaches_the_no_return_stop() {
    let d = dir("interp");
    std::fs::write(
        d.join("game.ldh"),
        "game T { target: dmg, edition: 1 }\nvar got: u8 = 0\nfn f(x: bool) -> u8 {\n  if x {\n    repeat 3 {\n      return 1\n    }\n  }\n}\nscene S {\n  got = f(false)\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, Path::new("/nonexistent/gbcli"), &["check", "game.ldh"]);
    eprintln!("check: {code:?} {out}");
    let checked_clean = code == Some(0);
    let (code, out) = ldh(
        &d,
        Path::new("/nonexistent/gbcli"),
        &["run", "game.ldh", "--logic-ticks", "3"],
    );
    eprintln!("run: {code:?} {out}");
    assert!(
        !(checked_clean && out.contains("D-NO-RETURN refuses")),
        "checked clean, then the run stopped:\n{out}"
    );
}
