//! Review rv202's CLI probes of `ldh lint` (commit a1cfc00e).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A constant `ldh check` refuses (D-LET-FAULTS, ldh-interp's constant
/// pass), with an unread `let` that ldh-lint flags.
const FAULTING: &str = "\
game Demo { target: dmg, edition: 1 }
fn zero() -> u8 {
  return 0
}
let B: u8 = 10 / zero()
scene Play {
  let y: u8 = 1
  wait 1
}
start Play
";

fn workdir(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-rv202-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), text).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

/// 08 Revision 1102: "A game with an error reports its errors and no
/// lint". A game `ldh check` refuses must not be linted as if accepted.
#[test]
#[ignore = "rv202 red probe"]
fn rv202_lint_reports_the_error_check_reports_and_no_lint() {
    let dir = workdir("faults", FAULTING);
    let check = ldh(&dir, &["check"]);
    assert_eq!(check.status.code(), Some(1), "check refuses it");
    let o = ldh(&dir, &["lint"]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("error[D-LET-FAULTS]"), "{out}");
    assert!(!out.contains("lint["), "{out}");
}
