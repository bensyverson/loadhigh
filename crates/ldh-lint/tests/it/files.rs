//! The lints on a file's text: L-LONG-FILE and L-MAGIC-NUMBER.

use crate::support::{GAME, one, silent};

fn padded(lines: usize) -> String {
    let mut src = format!("{GAME}scene S {{\n  wait 1\n}}\nstart S\n");
    while src.lines().count() < lines {
        src.push_str("// padding\n");
    }
    src
}

#[test]
fn a_file_of_400_lines_or_more_is_long() {
    let d = one(&padded(400), "L-LONG-FILE");
    assert_eq!(d.message, "t.ldh is 400 lines; a module stays under 400");
    assert_eq!(
        d.remedy.as_deref(),
        Some("split it into modules by topic and use them")
    );
    assert_eq!((d.primary.line, d.primary.col), (1, 1));
}

#[test]
fn a_file_under_400_lines_is_not_long() {
    silent(&padded(399), "L-LONG-FILE");
}

fn thrice(value: &str) -> String {
    format!(
        "{GAME}proc p() {{\n  var a: u16 = 0\n  a = {value}\n  a = {value}\n  a = {value}\n  text \"{{a}}\" at (1, 1)\n}}\n"
    )
}

#[test]
fn a_number_written_three_times_in_a_file_is_magic() {
    let d = one(&thrice("300"), "L-MAGIC-NUMBER");
    assert_eq!(d.message, "300 appears 3 times in t.ldh (:4, :5, :6)");
    assert_eq!(
        d.remedy.as_deref(),
        Some("name it once: let NAME: u16 = 300")
    );
    assert_eq!(d.primary.line, 4);
}

#[test]
fn a_named_number_or_one_written_twice_is_not_magic() {
    let named = format!(
        "{GAME}let LIMIT: u16 = 300\nproc p() {{\n  var a: u16 = 0\n  a = LIMIT\n  a = LIMIT\n  a = LIMIT\n  text \"{{a}}\" at (1, 1)\n}}\n"
    );
    silent(&named, "L-MAGIC-NUMBER");
    let twice = thrice("300").replacen("  a = 300\n", "", 1);
    silent(&twice, "L-MAGIC-NUMBER");
}

#[test]
fn zero_and_one_are_never_magic() {
    silent(&thrice("1"), "L-MAGIC-NUMBER");
}
