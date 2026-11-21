//! Review rv206's probes of `ldh check`'s font conversion
//! (crates/ldh/src/check_fonts.rs, commit 6e8993ca).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const TALK: &str = "name: talk

'H':
    @@....@@
    @@....@@
    @@....@@
    @@@@@@@@
    @@....@@
    @@....@@
    @@....@@
    ........

'I':
    ..@@@@..
    ...@@...
    ...@@...
    ...@@...
    ...@@...
    ...@@...
    ..@@@@..
    ........
";

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv206")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    d
}

fn ldh(dir: &Path, bin: &Path, tmp: Option<&Path>, args: &[&str]) -> (Option<i32>, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir).env("LDH_GBCLI", bin);
    if let Some(t) = tmp {
        c.env("TMPDIR", t);
    }
    let o = c.output().unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

/// `ldh check` converts in a temporary folder and leaves nothing behind,
/// whether a glyph is missing or not.
#[test]
fn ldh_check_leaves_no_temporary_folder() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = dir("tmp");
    std::fs::write(d.join("assets/fonts/talk.yaff"), TALK).unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"HI!\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let tmp = d.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let (code, out) = ldh(&d, &bin, Some(&tmp), &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    let left: Vec<_> = std::fs::read_dir(&tmp).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
}

/// A game of two files checked as a folder: the font and manifest in one,
/// the text in the other; the report names the text's file.
#[test]
fn ldh_check_of_a_folder_game_reports_the_texts_file() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = dir("folder");
    std::fs::write(d.join("assets/fonts/talk.yaff"), TALK).unwrap();
    std::fs::write(
        d.join("a.ldh"),
        "scene S {\n  text \"HI!\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    std::fs::write(
        d.join("b.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, None, &["check", "."]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("a.ldh:2:"), "{out}");
    assert_eq!(out.matches("D-FONT-MISSING-GLYPH").count(), 1, "{out}");
}

/// A game the checker refuses for another reason needs no gbcli, though
/// it declares a font.
#[test]
fn a_refused_game_with_a_font_needs_no_gbcli() {
    let d = dir("refused");
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  x = 1\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(
        &d,
        Path::new("/nonexistent/gbcli"),
        None,
        &["check", "f.ldh"],
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(!out.contains("toolchain_missing"), "{out}");
}

/// A font whose file is missing: before 6e8993ca `ldh check` read no asset
/// and passed; now gbcli's io_failed stops it as `build_failed` (exit 4),
/// remedied "check the path's permissions and the free disk space",
/// rather than a diagnostic (08 has D-ASSET-MISSING for this).
#[test]
fn ldh_check_of_a_font_whose_file_is_missing() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = dir("nofile");
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"HI\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, None, &["check", "f.ldh"]);
    assert!(!out.contains("build_failed"), "exit {code:?}\n{out}");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("D-ASSET-MISSING"), "{out}");
    assert!(out.contains("f.ldh:2:"), "{out}");
    assert!(out.contains("assets/fonts/talk.yaff"), "{out}");
}

/// One font present and one absent: the absent one is reported and the
/// present one is still converted, so its missing glyph is too.
#[test]
fn an_absent_font_does_not_hide_the_present_ones_glyphs() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = dir("mixed");
    std::fs::write(d.join("assets/fonts/talk.yaff"), TALK).unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nfont gone fixed\nscene S {\n  text \"HI!\" at (0, 0) on bg font talk\n  text \"A\" at (0, 1) on bg font gone\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, None, &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert_eq!(out.matches("D-ASSET-MISSING").count(), 1, "{out}");
    assert_eq!(out.matches("D-FONT-MISSING-GLYPH").count(), 1, "{out}");
}

/// A font file that exists but is malformed keeps gbcli's message.
#[test]
fn a_malformed_font_file_keeps_gbclis_message() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = dir("malformed");
    std::fs::write(d.join("assets/fonts/talk.yaff"), "not a font\n").unwrap();
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nfont talk fixed\nscene S {\n  text \"HI\" at (0, 0) on bg font talk\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&d, &bin, None, &["check", "f.ldh"]);
    assert_eq!(code, Some(4), "{out}");
    assert!(!out.contains("D-ASSET-MISSING"), "{out}");
}

/// A game that mentions no font needs no gbcli.
#[test]
fn a_game_with_no_font_needs_no_gbcli() {
    let d = dir("nofont");
    std::fs::write(
        d.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(
        &d,
        Path::new("/nonexistent/gbcli"),
        None,
        &["check", "f.ldh"],
    );
    assert_eq!(code, Some(0), "{out}");
}
