//! How `ldh fmt` writes (08 ▸ `ldh fmt`, Revision 1120): all or nothing
//! across one invocation's files, each replaced by a rename so a failed
//! write leaves the original, and a failure partway naming what was
//! already rewritten (review rv200 F2 to F4).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CANONICAL: &str = "scene S {\n  a = 1\n  b = 2\n}\n";
const MESSY: &str = "scene S {\n    a = 1; b = 2\n}\n";
const BROKEN: &str = "scene T {\n  x =\n}\n";

/// A fresh folder of its own for one test, holding `files` (paths may
/// name subfolders).
fn workdir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-fmtw-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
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

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

/// The names in `dir`, sorted, to see that no temporary file is left.
fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn a_refused_file_means_nothing_is_written_and_fmt_says_so() {
    let dir = workdir("refused", &[("a.ldh", MESSY), ("b.ldh", BROKEN)]);
    let o = ldh(&dir, &["fmt"]);
    assert_eq!(o.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&o.stdout);
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(stdout.contains("error[D-SYNTAX]"), "{stdout}");
    assert!(
        !stdout.contains("a.ldh\n"),
        "a.ldh is named as changed: {stdout}"
    );
    assert!(stderr.contains("nothing was written"), "{stderr}");
    assert_eq!(read(dir.join("a.ldh")), MESSY);
    let o = ldh(&dir, &["fmt", "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["result"]["changed"], serde_json::json!([]));
    assert!(
        v["warnings"][0]
            .as_str()
            .is_some_and(|w| w.contains("nothing was written")),
        "{v}"
    );
    // --check reports the file's first difference and the other file's error.
    let o = ldh(&dir, &["fmt", "--check"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("a.ldh:"));
}

#[test]
fn a_clean_run_leaves_no_temporary_file() {
    let dir = workdir("clean", &[("a.ldh", MESSY), ("b.ldh", CANONICAL)]);
    let o = ldh(&dir, &["fmt"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(read(dir.join("a.ldh")), CANONICAL);
    assert_eq!(names(&dir), ["a.ldh", "b.ldh"]);
}

#[cfg(unix)]
#[test]
fn a_rewritten_file_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = workdir("mode", &[("a.ldh", MESSY)]);
    let a = dir.join("a.ldh");
    fs::set_permissions(&a, fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(ldh(&dir, &["fmt"]).status.code(), Some(0));
    assert_eq!(read(&a), CANONICAL);
    assert_eq!(
        fs::metadata(&a).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[cfg(unix)]
#[test]
fn a_linked_file_stays_a_link_and_its_target_is_rewritten() {
    let dir = workdir("link", &[("other/x.ldh", MESSY), ("game/b.ldh", CANONICAL)]);
    std::os::unix::fs::symlink("../other/x.ldh", dir.join("game/a.ldh")).unwrap();
    let o = ldh(&dir.join("game"), &["fmt"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let link = fs::symlink_metadata(dir.join("game/a.ldh")).unwrap();
    assert!(link.file_type().is_symlink(), "the link was replaced");
    assert_eq!(read(dir.join("other/x.ldh")), CANONICAL);
    assert_eq!(names(&dir.join("other")), ["x.ldh"]);
}

/// A folder that cannot take the temporary file: the write fails before
/// any file is replaced, so the files before it stay as they were.
#[cfg(unix)]
#[test]
fn a_write_that_fails_before_any_rename_leaves_every_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = workdir("stage", &[("a.ldh", MESSY), ("sub/b.ldh", MESSY)]);
    let sub = dir.join("sub");
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).unwrap();
    let o = ldh(&dir, &["fmt"]);
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(5), "{stderr}");
    assert!(stderr.contains("sub/b.ldh"), "{stderr}");
    assert!(stderr.contains("nothing was written"), "{stderr}");
    assert_eq!(read(dir.join("a.ldh")), MESSY);
    assert_eq!(read(sub.join("b.ldh")), MESSY);
    assert_eq!(names(&dir), ["a.ldh", "sub"]);
    assert_eq!(names(&sub), ["b.ldh"]);
}

/// A rename that fails after another succeeded: the error names the file
/// already rewritten, and the failed file's temporary file goes.
#[test]
fn a_rename_that_fails_partway_names_the_files_already_rewritten() {
    let dir = workdir("commit", &[("a.ldh", MESSY), ("b.ldh", MESSY)]);
    let name = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let changed = vec![
        (name("a.ldh"), CANONICAL.to_owned()),
        (name("b.ldh"), CANONICAL.to_owned()),
    ];
    let staged = ldh::fmt::stage(&changed).unwrap();
    let err = ldh::fmt::commit(staged, |from, to| {
        if to.ends_with("b.ldh") {
            Err(io::Error::other("injected"))
        } else {
            fs::rename(from, to)
        }
    })
    .unwrap_err();
    assert_eq!(err.exit, 5);
    assert!(err.message.contains(&name("b.ldh")), "{}", err.message);
    assert!(
        err.message
            .contains(&format!("already rewritten: {}", name("a.ldh"))),
        "{}",
        err.message
    );
    assert_eq!(read(dir.join("a.ldh")), CANONICAL);
    assert_eq!(read(dir.join("b.ldh")), MESSY);
    assert_eq!(names(&dir), ["a.ldh", "b.ldh"]);
}
