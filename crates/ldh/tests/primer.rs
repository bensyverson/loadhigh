//! `ldh` with no arguments prints the primer and exits 0 (design part 07 ▸ Verbs).

use std::process::Command;

#[test]
fn bare_ldh_prints_a_primer_of_at_most_forty_lines_and_exits_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .output()
        .expect("the ldh binary runs");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(
        stdout.starts_with("ldh "),
        "primer opens with its name: {stdout:?}"
    );
    assert!(stdout.lines().count() <= 40, "primer is over 40 lines");
    assert!(output.stderr.is_empty(), "nothing on stderr");
    assert_eq!(output.status.code(), Some(0));
}
