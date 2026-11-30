//! `ldh version` and its alias `ldh --version` (07 ▸ `ldh version`). The
//! commit is whatever this binary was built from, so the tests pin the
//! shape and hold it to git, never to a hash.

use std::process::{Command, Output};

fn ldh(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .output()
        .expect("the ldh binary runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn version_prints_the_version_commit_date_and_tree() {
    let o = ldh(&["version"]);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    assert!(o.stderr.is_empty());
    let out = stdout(&o);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(lines[0], format!("ldh {}", env!("CARGO_PKG_VERSION")));
    let commit = lines[1].strip_prefix("commit: ").expect(&out);
    assert!(
        commit == "unknown" || commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
        "{out}"
    );
    assert!(lines[2].starts_with("date: "), "{out}");
    let tree = lines[3].strip_prefix("tree: ").expect(&out);
    assert!(["clean", "dirty", "unknown"].contains(&tree), "{out}");
    // In a checkout the stamp is a real commit of it.
    if commit != "unknown" {
        let known = Command::new("git")
            .arg("-C")
            .arg(env!("CARGO_MANIFEST_DIR"))
            .args(["cat-file", "-e", &format!("{commit}^{{commit}}")])
            .status()
            .unwrap();
        assert!(known.success(), "{commit}");
    }
}

#[test]
fn the_version_flag_is_the_verb() {
    assert!(stdout(&ldh(&["--version"])).starts_with("ldh "));
    assert_eq!(stdout(&ldh(&["--version"])), stdout(&ldh(&["version"])));
    assert_eq!(
        stdout(&ldh(&["--version", "--json"])),
        stdout(&ldh(&["version", "--json"]))
    );
}

#[test]
fn version_json_is_the_envelope() {
    let out = stdout(&ldh(&["version", "--json"]));
    assert_eq!(out.lines().count(), 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["warnings"], serde_json::json!([]));
    let r = v["result"].as_object().unwrap();
    assert_eq!(r["version"], env!("CARGO_PKG_VERSION"));
    // Each is present even when unknown, as null.
    for key in ["commit", "date", "dirty"] {
        assert!(r.contains_key(key), "{key}: {out}");
    }
    assert_eq!(r.len(), 4, "{out}");
}

#[test]
fn version_help_is_the_page_and_says_how_to_update() {
    let page = ldh_help::help(&["version"]).expect("a page").text();
    for args in [
        &["version", "--help"][..],
        &["--version", "-h"][..],
        &["help", "version"][..],
    ] {
        assert_eq!(stdout(&ldh(args)), page, "{args:?}");
    }
    for want in [
        "cargo install --path crates/ldh --root ~/.local --locked",
        "--force",
        "ldh --version",
        "git -C CHECKOUT",
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
}

#[test]
fn version_help_says_how_a_homebrew_install_is_checked_and_updated() {
    let page = ldh_help::help(&["version"]).expect("a page").text();
    for want in [
        "brew install bensyverson/tap/ldh",
        "brew update",
        "brew outdated",
        "brew upgrade ldh",
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
    // A release bumps the crate version; the page must not name one.
    assert!(!page.contains(env!("CARGO_PKG_VERSION")), "{page}");
}

#[test]
fn version_takes_no_argument_and_no_other_flag() {
    for (args, message) in [
        (
            &["version", "x"][..],
            "ldh: bad_request: `ldh version` takes no argument; got `x`\n",
        ),
        (
            &["version", "--", "x"][..],
            "ldh: bad_request: `ldh version` takes no argument; got `x`\n",
        ),
        (
            &["version", "--short"][..],
            "ldh: bad_request: `ldh version` has no flag --short\n",
        ),
    ] {
        let o = ldh(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(o.stdout.is_empty());
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.starts_with(message), "{args:?}: {err}");
    }
}

#[test]
fn the_primer_points_a_reader_at_the_version() {
    let primer = ldh_help::primer();
    assert!(primer.contains("ldh help version"), "{primer}");
}
