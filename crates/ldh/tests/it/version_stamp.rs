//! The build's stamp (07 ▸ `ldh version`): `build.rs` and these tests share
//! `crates/ldh/stamp.rs`, which reads a workspace's commit, date and dirty
//! state from git, and names the files a change of which must restamp.

#[path = "../../stamp.rs"]
mod stamp;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("stamp")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// git in `dir`, deaf to the variables a hook sets and to the user's
/// config, so a test run inside `git commit` never touches this repo.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new("git");
    for var in stamp::GIT_ENV {
        cmd.env_remove(var);
    }
    let out = cmd
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_COMMITTER_DATE", "2026-01-02T03:04:05+05:30")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A committed workspace of the shape the stamp reads.
fn repo(name: &str) -> PathBuf {
    let dir = scratch(name).join("ws");
    write(&dir, "Cargo.toml", "[workspace]\n");
    write(&dir, "Cargo.lock", "\n");
    write(&dir, "crates/a/src/lib.rs", "\n");
    write(&dir, "README.md", "readme\n");
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    dir
}

#[test]
fn a_clean_checkout_is_stamped_with_its_head_and_date() {
    let dir = repo("clean");
    let s = stamp::read(&dir);
    assert_eq!(s.commit, Some(git(&dir, &["rev-parse", "HEAD"])));
    assert_eq!(s.date.as_deref(), Some("2026-01-02T03:04:05+05:30"));
    assert_eq!(s.dirty, Some(false));
}

#[test]
fn a_changed_or_new_source_file_is_dirty() {
    for (name, rel) in [
        ("edit", "crates/a/src/lib.rs"),
        ("new", "crates/a/src/more.rs"),
        ("manifest", "Cargo.toml"),
        ("lock", "Cargo.lock"),
    ] {
        let dir = repo(&format!("dirty-{name}"));
        write(&dir, rel, "// changed\n");
        assert_eq!(stamp::read(&dir).dirty, Some(true), "{name}");
    }
}

/// A user who hides untracked files from `git status` still gets them
/// counted.
#[test]
fn a_new_source_file_is_dirty_whatever_git_status_is_set_to_show() {
    let dir = repo("dirty-hidden-untracked");
    git(&dir, &["config", "status.showUntrackedFiles", "no"]);
    write(&dir, "crates/a/src/more.rs", "// new\n");
    assert_eq!(stamp::read(&dir).dirty, Some(true));
}

/// Only what the binary is built from counts, which is also all that
/// `build.rs` watches, so the stamp cannot go stale.
#[test]
fn a_change_the_build_does_not_read_is_not_dirty() {
    let dir = repo("docs");
    write(&dir, "README.md", "changed\n");
    write(&dir, "notes.txt", "new\n");
    write(&dir, "crates/a/tests/it/main.rs", "// a test\n");
    write(&dir, "crates/a/examples/print.rs", "// an example\n");
    let s = stamp::read(&dir);
    assert_eq!(s.dirty, Some(false));
    // Nor does a change to one rebuild: no watched path holds it.
    for rel in [
        "README.md",
        "crates/a/tests/it/main.rs",
        "crates/a/examples/print.rs",
    ] {
        let path = dir.join(rel);
        assert!(
            !s.watch.iter().any(|w| path.starts_with(w)),
            "{rel}: {:?}",
            s.watch
        );
    }
}

/// A linked worktree's `.git` is a file, its HEAD apart from the refs.
#[test]
fn a_worktree_is_stamped_with_its_own_head() {
    let dir = repo("worktree");
    let tree = dir.parent().unwrap().join("tree");
    git(
        &dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            tree.to_str().unwrap(),
        ],
    );
    write(&tree, "crates/a/src/lib.rs", "// side\n");
    git(&tree, &["commit", "-q", "-a", "-m", "two"]);
    assert!(tree.join(".git").is_file());
    let s = stamp::read(&tree);
    assert_eq!(s.commit, Some(git(&tree, &["rev-parse", "HEAD"])));
    assert_ne!(s.commit, stamp::read(&dir).commit);
    assert_eq!(s.dirty, Some(false));
}

#[test]
fn a_folder_that_is_no_checkout_has_no_commit() {
    let dir = std::env::temp_dir().join(format!("ldh-stamp-bare-{}", std::process::id()));
    write(&dir, "crates/a/src/lib.rs", "\n");
    let s = stamp::read(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!((s.commit, s.date, s.dirty), (None, None, None));
}

/// A source tarball unpacked inside another repository is not that
/// repository's commit.
#[test]
fn a_folder_inside_someone_elses_checkout_has_no_commit() {
    let outer = repo("outer");
    let inner = outer.join("vendor/ldh");
    write(&inner, "crates/a/src/lib.rs", "\n");
    let s = stamp::read(&inner);
    assert_eq!((s.commit, s.date, s.dirty), (None, None, None));
}

/// Every watched path exists (cargo reruns the script on every build for a
/// missing one), and some watched file changes when HEAD moves: a commit,
/// a checkout, and a commit on a branch whose ref was packed.
#[test]
fn the_watched_files_exist_and_see_head_move() {
    let dir = repo("watch");
    let tree = dir.parent().unwrap().join("tree");
    git(
        &dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            tree.to_str().unwrap(),
        ],
    );
    git(&dir, &["pack-refs", "--all"]);
    for ws in [&dir, &tree] {
        let watch = stamp::read(ws).watch;
        assert!(watch.iter().all(|p| p.exists()), "{watch:?}");
        for rel in ["crates/a/src", "Cargo.toml", "Cargo.lock"] {
            assert!(watch.contains(&ws.join(rel)), "{rel}: {watch:?}");
        }
        let seen = |paths: &[PathBuf]| -> Vec<String> {
            paths
                .iter()
                .filter(|p| !p.starts_with(ws.join("crates")) && **p != ws.join("crates"))
                .map(|p| format!("{p:?} {}", contents(p)))
                .collect()
        };
        let before = seen(&watch);
        git(ws, &["commit", "-q", "--allow-empty", "-m", "moved"]);
        assert_ne!(seen(&watch), before, "{watch:?}");
    }
}

/// A file's text, or a folder's files and theirs.
fn contents(p: &Path) -> String {
    if p.is_dir() {
        let mut inside: Vec<String> = fs::read_dir(p)
            .unwrap()
            .map(|e| contents(&e.unwrap().path()))
            .collect();
        inside.sort();
        inside.join("|")
    } else {
        fs::read_to_string(p).unwrap_or_default()
    }
}

/// With no reflog, the branch's own ref is what moves.
#[test]
fn without_a_reflog_a_commit_still_shows() {
    let dir = repo("no-reflog");
    git(&dir, &["config", "core.logAllRefUpdates", "false"]);
    fs::remove_dir_all(dir.join(".git/logs")).unwrap();
    for pack in [false, true] {
        if pack {
            git(&dir, &["pack-refs", "--all"]);
        }
        let watch = stamp::read(&dir).watch;
        let moved_files = || -> Vec<String> {
            watch
                .iter()
                .filter(|p| !p.starts_with(dir.join("crates")) && **p != dir.join("crates"))
                .map(|p| format!("{p:?} {}", contents(p)))
                .collect()
        };
        let before = moved_files();
        git(&dir, &["commit", "-q", "--allow-empty", "-m", "moved"]);
        assert_ne!(moved_files(), before, "packed {pack}: {watch:?}");
    }
}
