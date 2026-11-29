//! `ldh fmt` and `ldh fmt --check` (07 ▸ Verbs; 08 ▸ `ldh fmt`): criterion
//! Lgp's CLI half. `--check` exits 1 on a file the formatter would change
//! and 0 on canonical source; `fmt` rewrites and names what it changed; a
//! file that puts a field after a handler is D-ORDER, exit 1, untouched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CANONICAL: &str = "scene S {\n  a = 1\n  b = 2\n}\n";
const MESSY: &str = "scene S {\n    a = 1; b = 2\n}\n";
const ORDER: &str = "actor A 8x8 {\n  on press a { hp = 1 }\n  hp: u8 = 0\n}\n";

/// A fresh folder of its own for one test, holding `files`.
fn workdir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-fmt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        fs::write(dir.join(file), text).unwrap();
    }
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn read(dir: &Path, file: &str) -> String {
    fs::read_to_string(dir.join(file)).unwrap()
}

#[test]
fn fmt_check_exits_0_on_canonical_source_and_prints_nothing() {
    let dir = workdir("check-clean", &[("a.ldh", CANONICAL)]);
    let o = ldh(&dir, &["fmt", "--check", "."]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        stdout(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(stdout(&o), "");
}

#[test]
fn fmt_check_shows_the_first_difference_and_changes_nothing() {
    let dir = workdir("check-messy", &[("a.ldh", CANONICAL), ("b.ldh", MESSY)]);
    let o = ldh(&dir, &["fmt", "--check", "."]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert_eq!(
        stdout(&o),
        "b.ldh:2:3: first difference\n- \"    a = 1; b = 2\\n\"\n+ \"  a = 1\\n\"\n"
    );
    assert_eq!(read(&dir, "b.ldh"), MESSY);
}

#[test]
fn fmt_check_makes_a_missing_final_newline_visible() {
    let unterminated = CANONICAL.strip_suffix('\n').unwrap();
    let dir = workdir("check-newline", &[("a.ldh", unterminated)]);
    let o = ldh(&dir, &["fmt", "--check", "a.ldh"]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert_eq!(
        stdout(&o),
        "a.ldh:4:2: first difference\n- \"}\"\n+ \"}\\n\"\n"
    );
    assert_eq!(read(&dir, "a.ldh"), unterminated);
}

#[test]
fn fmt_rewrites_in_canonical_form_and_names_the_files_it_changed() {
    let dir = workdir("rewrite", &[("a.ldh", CANONICAL), ("b.ldh", MESSY)]);
    let o = ldh(&dir, &["fmt"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        stdout(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(stdout(&o), "b.ldh\n");
    assert_eq!(read(&dir, "b.ldh"), CANONICAL);
    assert_eq!(read(&dir, "a.ldh"), CANONICAL);
    let again = ldh(&dir, &["fmt", "--check"]);
    assert_eq!(again.status.code(), Some(0));
}

#[test]
fn fmt_takes_one_file() {
    let dir = workdir("one-file", &[("b.ldh", MESSY)]);
    let o = ldh(&dir, &["fmt", "b.ldh"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(read(&dir, "b.ldh"), CANONICAL);
}

#[test]
fn a_field_after_a_handler_is_d_order_exit_1_and_the_file_is_untouched() {
    for args in [&["fmt", "--check"][..], &["fmt"][..]] {
        let dir = workdir("order", &[("a.ldh", ORDER), ("b.ldh", MESSY)]);
        let o = ldh(&dir, args);
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        let out = stdout(&o);
        assert!(
            out.contains("a.ldh:3:3 in actor A: error[D-ORDER]: handler on press a at :2 comes before field hp at :3"),
            "{args:?}: {out}"
        );
        assert_eq!(read(&dir, "a.ldh"), ORDER, "{args:?}");
    }
}

#[test]
fn a_file_that_does_not_parse_is_reported_and_untouched() {
    let broken = "scene S {\n  if x {\n}\n";
    let dir = workdir("syntax", &[("a.ldh", broken)]);
    let o = ldh(&dir, &["fmt"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("error[D-SYNTAX]"), "{}", stdout(&o));
    assert_eq!(read(&dir, "a.ldh"), broken);
}

#[test]
fn fmt_check_json_lists_the_changed_files_and_the_errors() {
    let dir = workdir("json", &[("a.ldh", ORDER), ("b.ldh", MESSY)]);
    let o = ldh(&dir, &["fmt", "--check", "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["check"], true);
    assert_eq!(v["result"]["changed"], serde_json::json!(["b.ldh"]));
    assert_eq!(v["result"]["errors"][0]["code"], "D-ORDER");
}

#[test]
fn fmt_refuses_an_unknown_flag_and_a_second_path() {
    let dir = workdir("usage", &[("a.ldh", CANONICAL)]);
    let o = ldh(&dir, &["fmt", "--frob"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("`ldh fmt` has no flag --frob"));
    let o = ldh(&dir, &["fmt", "a.ldh", "b.ldh"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("takes one PATH"));
    let o = ldh(&dir, &["fmt", "--rev", "h-0"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not_built"));
}

#[test]
fn the_example_games_pass_fmt_check() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for game in [
        "examples/pong/pong.ldh",
        "examples/platformer/platformer.ldh",
        "examples/sokoban/sokoban.ldh",
        "examples/scroller/scroller.ldh",
        "examples/adventure/adventure.ldh",
        "crates/ldh-interp/tests/it/music_app/music.ldh",
        "crates/ldh-interp/tests/it/music_app/scenes.ldh",
        "crates/ldh-interp/tests/it/music_app/draw.ldh",
        "crates/ldh-interp/tests/it/music_app/ui.ldh",
        "crates/ldh-interp/tests/it/music_app/screens.ldh",
        "crates/ldh-interp/tests/it/music_app/pick.ldh",
        "crates/ldh-interp/tests/it/music_app/flair.ldh",
        "crates/ldh-interp/tests/it/music_app/opts.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_band.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_notes.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_held.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_drums.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_chooser.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_flair.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_options.ldh",
        "crates/ldh-interp/tests/it/music_app/tests_view.ldh",
    ] {
        let o = ldh(&repo, &["fmt", "--check", game]);
        assert_eq!(o.status.code(), Some(0), "{game}: {}", stdout(&o));
    }
}
