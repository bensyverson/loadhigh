//! D-FONT-MISSING-GLYPH through `ldh` (08 Revision 1141): a verb that
//! converts the game's art (`ldh build` and the verbs that build, `ldh run
//! --shot`, and a run that converts for a variable font or a parted
//! sprite) checks every literal drawn in a declared font against the
//! glyphs gbcli converted, and refuses one the font lacks as
//! `check_failed`, naming the first. `ldh check` converts the declared fonts
//! alone and reports it as an ordinary error (question 970 (b)).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

/// `talk`, with H, I and the space, and no `!`.
const TALK: &str = "name: talk

u+0020:
    ........
    ........
    ........
    ........
    ........
    ........
    ........
    ........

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

fn game(name: &str, width: &str, body: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("font-missing-glyph")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), TALK).unwrap();
    let src = format!(
        "game F {{ target: dmg, edition: 1 }}\nfont talk {width} from \"assets/fonts/talk.yaff\"\nscene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n"
    );
    std::fs::write(dir.join("f.ldh"), src).unwrap();
    dir
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o: Output = Command::new(env!("CARGO_BIN_EXE_ldh"))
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

const LACKS: &str = "  text \"HI!\" at (0, 0) on bg font talk\n";

#[test]
fn ldh_build_refuses_a_literal_using_a_glyph_its_font_lacks() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("build", "fixed", LACKS);
    let (code, out) = ldh(&dir, &bin, &["build", "f.ldh"]);
    assert_eq!(code, Some(4), "{out}");
    assert!(
        out.contains(
            "f.ldh does not check: 1 error; the first is f.ldh:4:8: D-FONT-MISSING-GLYPH: '!' (U+0021) is not in font talk"
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "draw it in assets/fonts/talk.yaff, or add it with gbcli font import FILE.bdf --chars"
        ),
        "{out}"
    );
    assert!(!dir.join("build/f.gb").exists(), "no ROM is written");
}

#[test]
fn ldh_build_builds_the_remedys_form() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game(
        "built",
        "fixed",
        "  text \"HI I\" at (0, 0) on bg font talk\n",
    );
    let (code, out) = ldh(&dir, &bin, &["build", "f.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn a_run_with_a_shot_refuses_it_too() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("shot", "fixed", LACKS);
    let (code, out) = ldh(
        &dir,
        &bin,
        &["run", "f.ldh", "--shot", "s.png", "--logic-ticks", "2"],
    );
    assert_eq!(code, Some(4), "{out}");
    assert!(out.contains("D-FONT-MISSING-GLYPH"), "{out}");
}

#[test]
fn a_test_run_that_converts_a_variable_font_refuses_it() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game(
        "variable",
        "variable",
        "  messages rows 2 at row 16 font talk\n  await say \"HI!\" speed max\n",
    );
    let (code, out) = ldh(&dir, &bin, &["run", "f.ldh", "--logic-ticks", "2"]);
    assert_eq!(code, Some(4), "{out}");
    assert!(
        out.contains("D-FONT-MISSING-GLYPH: '!' (U+0021) is not in font talk"),
        "{out}"
    );
}

/// 09 ▸ Fonts, as ruled in question 970 (b): `ldh check` converts the
/// declared fonts alone and reports it as an ordinary error, exit 1.
#[test]
fn ldh_check_reports_it_as_an_ordinary_error() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("check", "fixed", LACKS);
    let (code, out) = ldh(&dir, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("f.ldh:4:8: error[D-FONT-MISSING-GLYPH]")
            || out.contains("D-FONT-MISSING-GLYPH"),
        "{out}"
    );
    assert!(out.contains("'!' (U+0021) is not in font talk"), "{out}");
    assert!(out.contains("gbcli font import FILE.bdf --chars"), "{out}");
}

#[test]
fn ldh_check_json_carries_it_in_the_errors() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("check-json", "fixed", LACKS);
    let (code, out) = ldh(&dir, &bin, &["check", "f.ldh", "--json"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("\"D-FONT-MISSING-GLYPH\""), "{out}");
    assert!(out.contains("is not in font talk"), "{out}");
}

#[test]
fn ldh_check_is_silent_on_the_remedys_form() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game(
        "check-ok",
        "fixed",
        "  text \"HI I\" at (0, 0) on bg font talk\n",
    );
    let (code, out) = ldh(&dir, &bin, &["check", "f.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("D-FONT-MISSING-GLYPH"), "{out}");
}

/// A game that declares a font needs gbcli to check it.
#[test]
fn ldh_check_without_gbcli_for_a_font_is_toolchain_missing() {
    let dir = game("check-nogbcli", "fixed", LACKS);
    let (code, out) = ldh(&dir, Path::new("/nonexistent/gbcli"), &["check", "f.ldh"]);
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("toolchain_missing"), "{out}");
}

/// A game without a font checks with no gbcli at all.
#[test]
fn ldh_check_of_a_fontless_game_needs_no_gbcli() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("font-missing-glyph/fontless");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("f.ldh"),
        "game F { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let (code, out) = ldh(&dir, Path::new("/nonexistent/gbcli"), &["check", "f.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}
