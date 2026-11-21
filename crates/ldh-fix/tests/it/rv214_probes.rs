//! Review rv214's probes of `ldh fix`'s core (commit c2309f7b). Red ones
//! are ignored with the finding they confirm.

use ldh_diag::Code;
use ldh_fix::{FixOptions, Skip};

use crate::support::{after, file, fix_one};

/// D-TYPE-MISMATCH's `alive → alive as u8` removes a D-TYPE-MISMATCH;
/// D-UNKNOWN-NAME's `None → none` in a u8 adds one (refused alone, as
/// `refuses_a_fix_whose_recheck_adds_an_error_and_keeps_the_file` shows).
const MASKED: &str = "var alive: bool = true\nvar hp: u8 = alive\nvar s: u8 = None\n";

/// F1: the all-together re-check compares against the first check, so a
/// fix that removes an error of a code hides one that adds an error of it.
#[test]
fn rv214_f1_a_fix_that_removes_an_error_does_not_mask_one_that_adds_it() {
    let r = fix_one(MASKED, &FixOptions::default());
    assert_eq!(
        after(&r, "a.ldh"),
        MASKED.replace("= alive\n", "= alive as u8\n"),
        "None → none was applied: {:?}",
        r.applied
    );
    assert_eq!(r.skipped.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.skipped[0].change.code, Code::UnknownName);
    assert_eq!(
        r.skipped[0].why,
        Skip::WouldIntroduce(vec![Code::TypeMismatch])
    );
}

/// The new side of a one-hunk diff (the context and `+` lines), as text.
fn new_side(diff: &str) -> String {
    let mut out = String::new();
    for line in diff.lines().skip(3) {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('+')) {
            out.push_str(rest);
            out.push('\n');
        }
    }
    out
}

/// F2: D-ELSE-ON-NEW-LINE's edit is the `\n` alone when `else` starts its
/// line; the diff keeps the old line break and adds a trailing space.
#[test]
fn rv214_f2_the_diff_of_a_deleted_line_break_joins_the_lines() {
    let text = "var n: u8 = 0\nproc f() { if n == 0 { n = 1 }\nelse { n = 2 } }\n";
    let r = fix_one(text, &FixOptions::default());
    let fixed = after(&r, "a.ldh");
    assert_eq!(
        fixed,
        "var n: u8 = 0\nproc f() { if n == 0 { n = 1 } else { n = 2 } }\n"
    );
    let diff = r.diff();
    assert_eq!(new_side(&diff), fixed, "{diff}");
}

/// The same edit with the `else` indented spans into the next line, and
/// the diff is right: what F2 needs is an edit ending at a line's end.
#[test]
fn rv214_f2_an_indented_else_diffs_right() {
    let text = "var n: u8 = 0\nproc f() {\n  if n == 0 { n = 1 }\n  else { n = 2 }\n}\n";
    let r = fix_one(text, &FixOptions::default());
    let fixed = after(&r, "a.ldh");
    assert!(fixed.contains("} else {"), "{fixed}");
    assert_eq!(new_side(&r.diff()), fixed);
}

/// F3: an edit on a last line with no final newline: the diff writes the
/// line with one and no `\ No newline at end of file`, so `patch` rejects
/// the hunk.
#[test]
fn rv214_f3_a_last_line_without_a_newline_is_marked() {
    let r = fix_one("proc f() { let x: u8 = 1; x = 2 }", &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), "proc f() { var x: u8 = 1; x = 2 }");
    let diff = r.diff();
    assert!(diff.contains("\n\\ No newline at end of file\n"), "{diff}");
}

/// Sound: one change whose edits span two files is made in both.
#[test]
fn rv214_a_change_across_files_is_made_in_both() {
    let coin = "var total: u16 = 0\ntask add_coin(n: u8) {\n  total += n as u16\n}\n";
    let go = "task go() {\n  race { await add_coin(1) } with { wait 1 }\n}\n";
    let r = ldh_fix::fix(
        &[file("coin.ldh", coin), file("go.ldh", go)],
        &FixOptions::default(),
    )
    .unwrap();
    assert_eq!(r.applied.len(), 1, "{:?} {:?}", r.applied, r.skipped);
    assert_eq!(r.applied[0].code, Code::TaskNeverWaits);
    assert_eq!(
        after(&r, "coin.ldh"),
        coin.replace("task add_coin", "proc add_coin")
    );
    assert_eq!(
        after(&r, "go.ldh"),
        go.replace("await add_coin", "add_coin")
    );
}

/// Sound: CRLF, a byte-order mark and multi-byte text before an edit keep
/// their bytes, and the edit lands.
#[test]
fn rv214_bytes_around_an_edit_are_kept() {
    for text in [
        "proc f() {\r\n  let x: u8 = 1\r\n  x = 2\r\n}\r\n",
        "\u{feff}proc f() {\n  let x: u8 = 1\n  x = 2\n}\n",
        "// café ▼\nproc f() {\n  let x: u8 = 1\n  x = 2\n}",
    ] {
        let r = fix_one(text, &FixOptions::default());
        assert_eq!(after(&r, "a.ldh"), text.replace("let", "var"), "{text:?}");
    }
}

/// F1, the other order: the refused fix comes first, the removing one after.
#[test]
fn rv214_f1_the_refused_fix_before_the_removing_one() {
    let text = "var s: u8 = None\nvar alive: bool = true\nvar hp: u8 = alive\n";
    let r = fix_one(text, &FixOptions::default());
    assert_eq!(
        after(&r, "a.ldh"),
        text.replace("= alive\n", "= alive as u8\n")
    );
    assert_eq!(r.skipped.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.skipped[0].change.code, Code::UnknownName);
}

/// F4: a change that overlaps a refused one is judged on its own, not
/// skipped for an edit never made. (No pair of ldh-check's fixes shows it
/// yet, so this holds the order the loop takes: overlap against what was
/// kept.) Two refused `None → none` edits are each reported as refused.
#[test]
fn rv214_f4_refused_changes_are_each_judged() {
    let r = fix_one(
        "var s: u8 = None\nvar t: u8 = None\n",
        &FixOptions::default(),
    );
    assert!(r.applied.is_empty());
    assert!(
        r.skipped
            .iter()
            .all(|s| s.why == Skip::WouldIntroduce(vec![Code::TypeMismatch])),
        "{:?}",
        r.skipped
    );
}

/// Many fixes that each remove an error of their own: one check in all.
#[test]
fn fast_path_many_fixes_are_one_check() {
    let text = "proc f() {\n  let a: u8 = 1\n  a = 2\n  let b: u8 = 1\n  b = 2\n  let c: u8 = 1\n  c = 2\n}\n";
    let r = fix_one(text, &FixOptions::default());
    assert_eq!(r.applied.len(), 3, "{:?}", r.skipped);
    assert_eq!(r.checks, 1);
}

/// Fixes that are lints, with no error to remove: still one check.
#[test]
fn fast_path_lint_fixes_are_one_check() {
    let text =
        "var total: u8 = 0\nproc go() {\n  var x: u8 = 1\n  var y: u8 = 2\n  total = x + y\n}\n";
    let r = fix_one(text, &FixOptions::default());
    assert_eq!(r.applied.len(), 2, "{:?}", r.skipped);
    assert_eq!(r.checks, 1);
}

/// A cascade: one fix removes two errors (two assignments, one edit). It
/// removes more than its own and still takes the fast path.
#[test]
fn fast_path_a_cascade_is_one_check() {
    let text = "proc f() {\n  let a: u8 = 1\n  a = 2\n  a = 3\n}\n";
    let r = fix_one(text, &FixOptions::default());
    assert_eq!(r.applied.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.checks, 1);
}

/// F1 falls back: the expected drop in D-TYPE-MISMATCH did not happen, so
/// the changes are checked one at a time (one together, then two).
#[test]
fn fast_path_f1_falls_back_to_a_check_each() {
    let r = fix_one(MASKED, &FixOptions::default());
    assert_eq!(r.applied.len(), 1);
    assert_eq!(r.checks, 3);
}

/// F2 at the file's end: the edit takes the last line's break.
#[test]
fn rv214_f2_a_diff_marks_a_file_that_lost_its_final_newline() {
    let text = "proc f() { let x: u8 = 1; x = 2 }\n";
    let r = fix_one(text, &FixOptions::default());
    let diff = r.diff();
    assert!(
        diff.contains("+proc f() { var x: u8 = 1; x = 2 }\n"),
        "{diff}"
    );
    assert!(!diff.contains("No newline"), "{diff}");
}
