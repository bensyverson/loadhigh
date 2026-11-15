//! The binary's flags and argument edges beyond tests/cli.rs: `--target`,
//! `--color`, `--`, the help aliases, `--json` errors, file names and revs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CLEAN: &str = "\
game Demo { target: dmg, edition: 1 }
var count: u8 = 0
scene Play {
  wait press a
  count = count + 1
  goto Play
}
start Play
";

// A wider value stored narrower: `hp - dmg` on two `u8`s is a `u8` under the
// hard line (rulings ▸ Fifty-second round 1), so it no longer narrows.
const FAILING: &str = "var hp: u8 = 30\nproc heal(total: u16) {\n  hp = total\n}\n";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-flags")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn write(dir: &Path, rel: &str, text: &[u8]) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn code(o: &Output) -> Option<i32> {
    o.status.code()
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_str(out(o).trim()).unwrap_or_else(|e| panic!("{e}: {}", out(o)))
}

#[test]
fn target_dmg_is_accepted_and_reported_in_json() {
    let dir = scratch("target-dmg");
    write(&dir, "g.ldh", CLEAN.as_bytes());
    let o = ldh(&dir, &["check", "g.ldh", "--target", "dmg"]);
    assert_eq!(code(&o), Some(0), "{}", err(&o));
    let o = ldh(&dir, &["check", "--target", "dmg", "--json", "g.ldh"]);
    assert_eq!(json(&o)["result"]["target"], "dmg");
}

#[test]
fn a_target_this_ldh_does_not_build_is_a_usage_error_listing_the_valid_ones() {
    let dir = scratch("target-nes");
    write(&dir, "g.ldh", CLEAN.as_bytes());
    let o = ldh(&dir, &["check", "g.ldh", "--target", "nes"]);
    assert_eq!(code(&o), Some(2));
    assert_eq!(
        err(&o),
        "ldh: bad_request: no target `nes`\nremedy: this ldh builds: dmg; pass --target dmg, or leave it out for the game's target:\n"
    );
    let o = ldh(&dir, &["check", "g.ldh", "--target"]);
    assert_eq!(code(&o), Some(2));
    assert!(
        err(&o).starts_with("ldh: bad_request: `ldh check --target` needs a value\n"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_manifest_target_this_ldh_does_not_build_is_a_diagnostic_and_exit_1() {
    // Rulings ▸ Twenty-ninth round 5 (open question 55): it was the CLI
    // error unknown_target, exit 4; it is a mistake at a position in the
    // program, so it is a diagnostic with the rest.
    let dir = scratch("manifest-nes");
    write(
        &dir,
        "g.ldh",
        CLEAN.replace("target: dmg", "target: nes").as_bytes(),
    );
    let o = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code(&o), Some(1), "{}{}", out(&o), err(&o));
    assert!(err(&o).is_empty(), "{}", err(&o));
    assert!(
        out(&o).starts_with(
            "g.ldh:1:21 in game Demo: error[D-UNKNOWN-TARGET]: game Demo: nes is not a target this ldh builds\n  remedy: use a target name: dmg\n"
        ),
        "{}",
        out(&o)
    );
}

#[test]
fn color_colors_the_severity_label_and_only_when_asked() {
    let dir = scratch("color");
    write(&dir, "bad.ldh", FAILING.as_bytes());
    let o = ldh(&dir, &["check", "bad.ldh", "--color"]);
    assert_eq!(code(&o), Some(1));
    assert!(
        out(&o).contains("\u{1b}[1;31merror[D-NARROWING]\u{1b}[0m"),
        "{}",
        out(&o)
    );
    let o = ldh(&dir, &["check", "bad.ldh"]);
    assert!(!out(&o).contains('\u{1b}'), "{}", out(&o));
}

#[test]
fn a_path_after_a_double_dash_may_start_with_a_dash() {
    let dir = scratch("dashdash");
    write(&dir, "-x.ldh", CLEAN.as_bytes());
    let o = ldh(&dir, &["check", "--", "-x.ldh"]);
    assert_eq!(code(&o), Some(0), "{}", err(&o));
    assert!(out(&o).starts_with("rev -x.ldh h-"), "{}", out(&o));
    let o = ldh(&dir, &["check", "-x.ldh"]);
    assert_eq!(code(&o), Some(2));
}

#[test]
fn recipes_and_schema_are_aliases_of_their_help_forms() {
    let dir = scratch("aliases");
    for (alias, help) in [
        (&["recipes"][..], &["help", "recipes"][..]),
        (
            &["recipes", "countdown"][..],
            &["help", "recipes", "countdown"][..],
        ),
        (&["schema", "ir"][..], &["help", "schema", "ir"][..]),
    ] {
        let (a, h) = (ldh(&dir, alias), ldh(&dir, help));
        assert_eq!(
            (code(&a), out(&a), err(&a)),
            (code(&h), out(&h), err(&h)),
            "{alias:?}"
        );
    }
}

#[test]
fn version_flag_is_the_version_verb() {
    let dir = scratch("version");
    let o = ldh(&dir, &["--version"]);
    assert_eq!(code(&o), Some(2));
    assert!(
        err(&o).starts_with("ldh: not_built: ldh version is not built yet\n"),
        "{}",
        err(&o)
    );
}

#[test]
fn every_json_error_is_the_envelope_on_stdout_and_text_on_stderr() {
    let dir = scratch("json-errors");
    write(&dir, "notes.txt", b"x");
    for (args, exit, error_code) in [
        (&["check", "nosuch", "--json"][..], 4, "source_unreadable"),
        (&["check", "notes.txt", "--json"][..], 2, "bad_request"),
        (&["check", "--bogus", "--json"][..], 2, "bad_request"),
        (&["frob", "--json"][..], 2, "bad_request"),
        (&["measure", "--json"][..], 2, "not_built"),
        (&["run", "--rand-seed", "0", "--json"][..], 2, "bad_request"),
    ] {
        let o = ldh(&dir, args);
        assert_eq!(code(&o), Some(exit), "{args:?}");
        let v = json(&o);
        assert_eq!(v["ok"], false, "{args:?}");
        assert_eq!(v["error"]["code"], error_code, "{args:?}");
        assert_eq!(v["error"]["exit"], exit, "{args:?}");
        let text = format!(
            "ldh: {error_code}: {}\nremedy: {}\n",
            v["error"]["message"].as_str().unwrap(),
            v["error"]["remedy"].as_str().unwrap()
        );
        assert_eq!(err(&o), text, "{args:?}");
    }
}

#[test]
fn every_text_error_is_one_coded_line_and_a_remedy_on_stderr() {
    let dir = scratch("text-errors");
    for args in [
        &["check", "nosuch"][..],
        &["check", "a", "b"][..],
        &["frob"][..],
        &["help", "check", "extra"][..],
        &["run"][..],
    ] {
        let o = ldh(&dir, args);
        let e = err(&o);
        let lines: Vec<&str> = e.lines().collect();
        assert_eq!(lines.len(), 2, "{args:?}: {e}");
        assert!(lines[0].starts_with("ldh: "), "{e}");
        assert!(lines[1].starts_with("remedy: "), "{e}");
        assert!(out(&o).is_empty(), "{args:?}");
    }
}

#[test]
fn the_rev_hashes_the_files_raw_bytes_byte_order_mark_and_all() {
    let dir = scratch("rev-bom");
    let mut bytes = b"\xef\xbb\xbf".to_vec();
    bytes.extend_from_slice(CLEAN.as_bytes());
    write(&dir, "g.ldh", &bytes);
    let o = ldh(&dir, &["check", "g.ldh"]);
    let want = format!("rev g.ldh {}\n", ldh::rev::rev(&bytes));
    assert!(out(&o).ends_with(&want), "{}", out(&o));
}

#[cfg(unix)]
#[test]
fn a_folder_link_that_loops_is_named_with_exit_4() {
    let dir = scratch("link-loop");
    write(&dir, "game/src/a.ldh", CLEAN.as_bytes());
    std::os::unix::fs::symlink(dir.join("game"), dir.join("game/src/up")).unwrap();
    let o = ldh(&dir, &["check", "game"]);
    assert_eq!(code(&o), Some(4));
    assert_eq!(
        err(&o),
        "ldh: source_unreadable: the folder link `game/src/up` leads back to `game`, which is already being checked\nremedy: remove the link, or check the folder it leads to on its own\n"
    );
}
