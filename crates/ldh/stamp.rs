//! What `ldh version` says of the build, read from git by `build.rs` (and
//! held by `tests/it/version_stamp.rs`, which includes this file): the
//! commit, its date, and whether what the binary is built from differed from
//! it; and the files a change of which must read them again.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What the binary is built from is these files and everything in each
/// crate's folder but [`NOT_BUILT`]: what makes a tree dirty, and what
/// `build.rs` watches, so the two cannot disagree.
const MANIFESTS: [&str; 2] = ["Cargo.toml", "Cargo.lock"];
const CRATES: &str = "crates";
/// A crate's folders no binary is built from. Watching them would rebuild
/// `ldh` at every edit of any crate's tests.
const NOT_BUILT: [&str; 2] = ["tests", "examples"];

/// The variables that point git elsewhere than the folder it runs in, which
/// a hook sets.
pub const GIT_ENV: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
];

/// A build's stamp; `commit`, `date` and `dirty` are None where the
/// workspace is no git checkout of its own or git cannot be run.
pub struct Stamp {
    /// HEAD's full hash.
    pub commit: Option<String>,
    /// HEAD's committer date, ISO 8601.
    pub date: Option<String>,
    pub dirty: Option<bool>,
    /// Files and folders that exist, a change under which may change the
    /// stamp. Cargo reruns a build script on every build for a path that is
    /// missing.
    pub watch: Vec<PathBuf>,
}

/// The stamp of the workspace at `workspace`.
pub fn read(workspace: &Path) -> Stamp {
    let mut stamp = Stamp {
        commit: None,
        date: None,
        dirty: None,
        watch: inputs(workspace),
    };
    if !is_checkout(workspace) {
        return stamp;
    }
    stamp.commit = git(workspace, &["rev-parse", "HEAD"]);
    if stamp.commit.is_none() {
        return stamp;
    }
    stamp.date = git(workspace, &["log", "-1", "--format=%cI"]);
    // --no-optional-locks: a status that rewrites the index would take its
    // lock from under the person building.
    // --untracked-files: a user's status.showUntrackedFiles=no would call a
    // tree with a new source file clean.
    let mut status = vec![
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--",
    ];
    status.extend(MANIFESTS);
    status.push(CRATES);
    let excluded = NOT_BUILT.map(|d| format!(":(exclude,glob){CRATES}/*/{d}/**"));
    status.extend(excluded.iter().map(String::as_str));
    stamp.dirty = git(workspace, &status).map(|out| !out.is_empty());
    watch_head(workspace, &mut stamp.watch);
    stamp
}

/// The input files and folders there are.
fn inputs(workspace: &Path) -> Vec<PathBuf> {
    let entries = |dir: &Path| -> Vec<PathBuf> {
        let read = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut paths: Vec<PathBuf> = read.map(|e| e.path()).collect();
        paths.sort();
        paths
    };
    let built = |p: &PathBuf| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        !name.starts_with('.') && !NOT_BUILT.contains(&name)
    };
    let mut out: Vec<PathBuf> = MANIFESTS
        .iter()
        .map(|m| workspace.join(m))
        .filter(|p| p.exists())
        .collect();
    for member in entries(&workspace.join(CRATES)) {
        out.extend(entries(&member).into_iter().filter(built));
    }
    out
}

/// Whether `workspace` is a checkout's own root: a copy unpacked inside
/// another repository is not at that repository's commit.
fn is_checkout(workspace: &Path) -> bool {
    let top = git(workspace, &["rev-parse", "--show-toplevel"]);
    let canonical = |p: &Path| p.canonicalize().ok();
    top.is_some_and(|t| canonical(Path::new(&t)) == canonical(workspace))
}

/// Adds the git files that change when HEAD moves. git names each, since in
/// a linked worktree `.git` is a file, HEAD under its own folder there and
/// the branches in the main checkout's.
fn watch_head(workspace: &Path, watch: &mut Vec<PathBuf>) {
    let path =
        |name: &str| git(workspace, &["rev-parse", "--git-path", name]).map(|p| workspace.join(p));
    let mut add = |p: Option<PathBuf>| watch.extend(p.filter(|p| p.exists()));
    add(path("HEAD"));
    // The reflog gains a line at every move of HEAD.
    let log = path("logs/HEAD").filter(|p| p.exists());
    let branch = git(workspace, &["symbolic-ref", "-q", "HEAD"]).and_then(|r| path(&r));
    if log.is_some() {
        add(log);
        add(branch);
    } else {
        // Without one, the branch's ref; a packed ref has no file until a
        // commit writes it, in the nearest folder there is.
        add(branch.and_then(|b| b.ancestors().find(|p| p.exists()).map(Path::to_owned)));
        add(path("packed-refs"));
    }
}

/// git's output in `dir`, trimmed; None where it fails.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    for var in GIT_ENV {
        cmd.env_remove(var);
    }
    let out = cmd.arg("-C").arg(dir).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8(out.stdout).ok()?.trim().to_owned())
}
