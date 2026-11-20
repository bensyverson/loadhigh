//! Review rv200's probes of `ldh fmt`'s writes (crates/ldh/src/fmt.rs,
//! commit c68bebe5).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MESSY: &str = "scene S {\n    a = 1; b = 2\n}\n";
const BROKEN: &str = "scene T {\n  x =\n}\n";

fn workdir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-rv200-{}-{name}", std::process::id()));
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

/// One file of the game has a syntax error: fmt exits 1 with its
/// diagnostics, yet rewrites the game's other files (fmt.rs writes every
/// changed file whatever `diagnostics` holds).
#[test]
#[ignore = "red probe: fmt rewrites the other files of a game while refusing one"]
fn rv200_fmt_writes_other_files_while_refusing_one() {
    let dir = workdir("mixed", &[("a.ldh", MESSY), ("b.ldh", BROKEN)]);
    let o = ldh(&dir, &["fmt", "."]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(dir.join("a.ldh")).unwrap(),
        MESSY,
        "a.ldh was rewritten though fmt refused the game"
    );
}

/// A write that fails on the second file leaves the first rewritten, and
/// the error (exit 5) names only the file that failed.
#[test]
#[ignore = "red probe: a failed write leaves earlier files rewritten and unreported"]
fn rv200_fmt_failed_write_leaves_earlier_files_rewritten() {
    let dir = workdir("readonly", &[("a.ldh", MESSY), ("b.ldh", MESSY)]);
    let b = dir.join("b.ldh");
    let mut perms = fs::metadata(&b).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&b, perms).unwrap();
    let o = ldh(&dir, &["fmt", "."]);
    assert_eq!(o.status.code(), Some(5));
    assert_eq!(
        fs::read_to_string(dir.join("a.ldh")).unwrap(),
        MESSY,
        "a.ldh was rewritten though fmt failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// fmt rewrites in place (`fs::write` truncates, then writes): a write
/// that fails partway leaves neither the original nor the formatted text.
/// The failure here is a 1-block (512-byte) file-size limit.
#[cfg(unix)]
#[test]
#[ignore = "red probe: a write that fails partway destroys the original file"]
fn rv200_fmt_partial_write_destroys_the_file() {
    let big = format!("scene S {{\n{}}}\n", "    a = 1; b = 2\n".repeat(100));
    let dir = workdir("partial", &[("a.ldh", &big)]);
    let o = Command::new("sh")
        .arg("-c")
        .arg("ulimit -f 1; exec \"$0\" fmt a.ldh")
        .arg(env!("CARGO_BIN_EXE_ldh"))
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(!o.status.success());
    let after = fs::read_to_string(dir.join("a.ldh")).unwrap();
    assert_eq!(
        after,
        big,
        "a.ldh is {} bytes of {}",
        after.len(),
        big.len()
    );
}
