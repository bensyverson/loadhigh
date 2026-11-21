//! `ldh fix --dry-run`'s diff (08 ▸ `ldh fix`): a unified diff of each
//! file the fixes change, three lines of context, nearby edits in one hunk.

use ldh_fix::FixOptions;

use crate::support::{file, fix_one};

#[test]
fn a_one_line_change_is_one_hunk_with_its_context() {
    let r = fix_one(
        "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(
        r.diff(),
        "--- a.ldh\n+++ a.ldh\n@@ -1,4 +1,4 @@\n proc f() {\n-  let x: u8 = 1\n+  var x: u8 = 1\n   x = 2\n }\n"
    );
}

#[test]
fn far_apart_edits_are_separate_hunks() {
    let mut text = String::from("proc f() {\n  let x: u8 = 1\n  x = 2\n");
    for i in 0..10 {
        text.push_str(&format!("  var y{i}: u8 = {i}\n  y{i} += 1\n"));
    }
    text.push_str("  let z: u8 = 1\n  z = 2\n}\n");
    let r = fix_one(&text, &FixOptions::default());
    let diff = r.diff();
    let hunks: Vec<&str> = diff.lines().filter(|l| l.starts_with("@@")).collect();
    assert_eq!(hunks, ["@@ -1,5 +1,5 @@", "@@ -21,6 +21,6 @@"], "{diff}");
    assert!(
        diff.contains("-  let z: u8 = 1\n+  var z: u8 = 1\n"),
        "{diff}"
    );
}

#[test]
fn a_deleted_line_part_and_an_insertion_show_as_lines() {
    let r = fix_one(
        "task add_coin() {\n}\ntask go() {\n  race { await add_coin() } with { wait 1 }\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(
        r.diff(),
        "--- a.ldh\n+++ a.ldh\n@@ -1,5 +1,5 @@\n-task add_coin() {\n+proc add_coin() {\n }\n \
         task go() {\n-  race { await add_coin() } with { wait 1 }\n+  race { add_coin() } with { wait 1 }\n }\n"
    );
}

#[test]
fn only_changed_files_are_in_the_diff() {
    let r = ldh_fix::fix(
        &[
            file("a.ldh", "var total: u8 = 0\n"),
            file("b.ldh", "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n"),
        ],
        &FixOptions::default(),
    )
    .unwrap();
    let diff = r.diff();
    assert!(diff.starts_with("--- b.ldh\n+++ b.ldh\n"), "{diff}");
    assert!(!diff.contains("a.ldh"), "{diff}");
}

#[test]
fn nothing_changed_is_an_empty_diff() {
    let r = fix_one("var s: u8 = None\n", &FixOptions::default());
    assert_eq!(r.diff(), "");
}
