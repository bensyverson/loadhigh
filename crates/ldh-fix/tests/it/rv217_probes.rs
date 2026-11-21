//! Review rv217's probes of the diagnostics audit's deletion and
//! meaning-keeping fixes (commit e3f9a63b). Each runs the game on the
//! interpreter before the fix (where it runs) or states what it meant,
//! and after. Red ones are ignored with the finding they confirm.

use ldh_diag::{Code, Severity};
use ldh_fix::FixOptions;
use ldh_interp::{Interp, RunOptions};
use std::collections::BTreeMap;

use crate::support::{after, file, fix_one};

/// The diagnostics of the one-file game `text`, as code names.
fn codes(text: &str) -> Vec<String> {
    let r = ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles");
    r.diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// Whether the one-file game `text` checks with no error.
fn clean(text: &str) -> bool {
    let r = ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles");
    !r.diagnostics.iter().any(|d| d.severity == Severity::Error)
}

/// The vars of the one-file game `text` after `ticks` ticks, or the run's
/// error.
fn vars(text: &str, ticks: u32) -> Result<BTreeMap<String, i64>, String> {
    let game = ldh_check::parse_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles");
    let check = game.check();
    let checked = check.checked.expect("it parses");
    let mut i = Interp::start(&checked, &RunOptions::default()).map_err(|e| format!("{e:?}"))?;
    for _ in 0..ticks {
        i.tick(&[]).map_err(|e| format!("{e:?}"))?;
    }
    Ok(i.record().vars)
}

/// `text` after `ldh fix` with no `--all`, asserting a fix of `code` was
/// made and the result checks with no error.
fn fixed(code: Code, text: &str) -> String {
    let r = fix_one(text, &FixOptions::default());
    assert!(
        r.applied.iter().any(|c| c.code == code),
        "no {} fix: applied {:?} skipped {:?}\n{:?}",
        code.name(),
        r.applied,
        r.skipped,
        codes(text)
    );
    let out = after(&r, "a.ldh").to_owned();
    assert!(clean(&out), "after:\n{out}\n{:?}", codes(&out));
    out
}

#[test]
fn rv217_helper_runs_a_game() {
    let v = vars(
        "var n: u8 = 0\nscene Play {\n  n = 3\n  wait 1\n}\nstart Play\n",
        2,
    )
    .unwrap();
    assert_eq!(v["n"], 3);
}

/// Prints the check and the default fix of `text`, and, where the game
/// runs before and after, the vars of each after `ticks` ticks.
fn show(text: &str, ticks: u32) {
    eprintln!("=== before: {:?}", codes(text));
    let r = fix_one(text, &FixOptions::default());
    let out = after(&r, "a.ldh");
    let applied: Vec<_> = r.applied.iter().map(|c| c.code.name()).collect();
    let skipped: Vec<_> = r
        .skipped
        .iter()
        .map(|s| (s.change.code.name(), format!("{:?}", s.why)))
        .collect();
    eprintln!(
        "{out}--- applied {applied:?} skipped {skipped:?}\nafter: {:?}",
        codes(out)
    );
    if text.contains("start ") {
        if clean(text) {
            eprintln!("run before: {:?}", vars(text, ticks));
        }
        if clean(out) {
            eprintln!("run after:  {:?}", vars(out, ticks));
        }
    }
}

/// Cases from the file `RV217` names, split at lines of `=====`.
#[test]
#[ignore = "scratch: rv217's driver"]
fn rv217_scratch() {
    let Some(path) = std::env::var_os("RV217") else {
        return;
    };
    let all = std::fs::read_to_string(path).unwrap();
    for t in all.split("=====\n") {
        if !t.trim().is_empty() {
            show(t, 10);
        }
    }
}

// ---- D-PALETTE-NAME: the lowercased name a local already holds --------------

/// `Red` lowercased is `red`, which a local in the scene names: renamed,
/// `cur = Red` reads the local, which holds `blue` (`n` is 1 then).
const RED_LOCAL: &str = "palette Red (white, lightgray, darkgray, black)\npalette blue (black, darkgray, lightgray, white)\nvar cur: palette = Red\nvar n: u8 = 0\nscene Play {\n  let red = blue\n  cur = Red\n  if cur == blue { n = 1 }\n  wait 1\n}\nstart Play\n";

/// F1: the rename to `red` binds the local `red` at the use, and the
/// fixed game checks clean but sets `cur` to `blue`.
#[test]
#[ignore = "red: rv217 F1"]
fn rv217_f1_a_palette_rename_never_lands_on_a_local_of_that_name() {
    let out = fixed(Code::PaletteName, RED_LOCAL);
    // What the author meant: the palette, with the local out of the way.
    let meant = RED_LOCAL
        .replace("Red", "red")
        .replace("let red = blue", "let other = blue");
    assert!(clean(&meant), "{:?}", codes(&meant));
    assert_eq!(vars(&out, 2).unwrap(), vars(&meant, 2).unwrap(), "{out}");
}

/// F1 too: a parameter named like the lowercased palette.
#[test]
#[ignore = "red: rv217 F1"]
fn rv217_f1_a_palette_rename_never_lands_on_a_parameter_of_that_name() {
    let text = "palette Red (white, lightgray, darkgray, black)\npalette blue (black, darkgray, lightgray, white)\nvar cur: palette = Red\nvar n: u8 = 0\nproc paint(red: palette) {\n  cur = Red\n  if cur == blue { n = 1 }\n}\nscene Play {\n  paint(blue)\n  wait 1\n}\nstart Play\n";
    let out = fixed(Code::PaletteName, text);
    let meant = text
        .replace("Red", "red")
        .replace("paint(red: palette)", "paint(other: palette)");
    assert!(clean(&meant), "{:?}", codes(&meant));
    assert_eq!(vars(&out, 2).unwrap(), vars(&meant, 2).unwrap(), "{out}");
}

// ---- D-MIXED-TYPES: a widening pushed inside the narrow operand -------------

/// `a * 2` is the u8 operand the message names; the fix widens `a` inside
/// it, so the product is u16 and no longer overflows.
const MIXED: &str = "var r: u16 = 0\nvar a: u8 = 200\nvar b: u16 = 1\nscene Play {\n  r = a * 2 + b\n  wait 1\n}\nstart Play\n";

/// F2: the fix writes `(a as u16) * 2 + b`, which gives 401 where the
/// operand as typed, `a * 2` in u8, overflows (the interpreter's debug
/// check stops; the ROM wraps to 145): the widening changes the inner
/// arithmetic, not only the meeting.
#[test]
#[ignore = "red: rv217 F2"]
fn rv217_f2_widening_casts_the_operand_not_its_leaves() {
    let out = fixed(Code::MixedTypes, MIXED);
    let as_typed = MIXED.replace("a * 2 + b", "((a * 2) as u16) + b");
    assert!(clean(&as_typed), "{:?}", codes(&as_typed));
    assert!(vars(&as_typed, 2).is_err(), "u8 200 * 2 stops the run");
    assert_eq!(vars(&out, 2), vars(&as_typed, 2), "{out}");
}

// ---- Comments beside a moved or deleted statement ---------------------------

/// F4: D-ORDER moves the field's own lines to the handler's line, so the
/// comment above the field stays behind (now above `loop`) and the field
/// lands under the handler's comment.
#[test]
#[ignore = "red: rv217 F4"]
fn rv217_f4_a_moved_field_takes_its_comment_and_leaves_the_handlers() {
    let text = "actor Ball 8x8 {\n  vx: i8 = 0\n  // the A handler\n  on press a {\n    hp = 2\n  }\n  // hit points\n  hp: u8 = 3\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n";
    let out = fixed(Code::Order, text);
    assert_eq!(
        out,
        "actor Ball 8x8 {\n  vx: i8 = 0\n  // hit points\n  hp: u8 = 3\n  // the A handler\n  on press a {\n    hp = 2\n  }\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n"
    );
}

/// F5: a deleted statement's trailing comment stays, on a line of its own,
/// and a `;` before a deletion on the same line stays.
#[test]
#[ignore = "red: rv217 F5"]
fn rv217_f5_a_deleted_statement_takes_its_trailing_comment_and_separator() {
    let text = "var n: u8 = 0\nproc f() {\n  return\n  n = 1 // set n\n}\nproc g() {\n  if n == 0 { return; n = 2 }\n}\nscene Play {\n  f()\n  g()\n  wait 1\n}\n";
    let out = fixed(Code::Unreachable, text);
    assert!(!out.contains("set n"), "{out}");
    assert!(!out.contains("return; }"), "{out}");
}

// ---- CRLF --------------------------------------------------------------------

/// F3: the never-none unwrap's last deletion runs from the last kept
/// statement to the closing brace's newline, so it takes that line's `\r`
/// and the kept line ends in a bare `\n` in a CRLF file.
#[test]
#[ignore = "red: rv217 F3"]
fn rv217_f3_an_unwrapped_if_keeps_crlf() {
    let lf = "actor Ball 8x8 { vx: i8 = 0 }\nproc push(b: Ball) {\n  if b != none {\n    b.vx = 1\n    b.vx = 2\n  }\n}\n";
    let crlf = lf.replace('\n', "\r\n");
    let out = fixed(Code::NeverNone, &crlf);
    assert_eq!(out.replace("\r\n", "\n"), fixed(Code::NeverNone, lf));
    assert_eq!(
        out.matches('\n').count(),
        out.matches("\r\n").count(),
        "{out:?}"
    );
}

/// The other deletions and the moves keep CRLF.
#[test]
fn rv217_the_other_deletions_keep_crlf() {
    let cases = [
        (Code::WaitZero, "scene Play {\n  wait 0\n  wait 1\n}\n"),
        (
            Code::Unreachable,
            "scene Play {\n  wait 1\n  goto Play\n  wait 2\n  wait 3\n}\n",
        ),
        (Code::Order, "scene Play {\n  wait 1\n  n: u8 = 0\n}\n"),
        (Code::Syntax, "var x: u8 = 0\nproc f() {\n  x++\n}\n"),
    ];
    for (code, lf) in cases {
        let crlf = lf.replace('\n', "\r\n");
        let out = fixed(code, &crlf);
        assert_eq!(out.replace("\r\n", "\n"), fixed(code, lf));
        assert_eq!(
            out.matches('\n').count(),
            out.matches("\r\n").count(),
            "{out:?}"
        );
    }
}

// ---- D-NEVER-NONE's if: a condition with an effect --------------------------

/// A proc call is the only effect a condition can hold (a `fn` cannot
/// write), and in a condition it is D-PROC-IN-EXPRESSION: its hoisting
/// fix makes a local that D-NEVER-NONE then reports, so it is skipped,
/// and the call is never deleted.
const BUMP: &str = "actor Ball 8x8 { vx: i8 = 0 }\nvar n: u8 = 0\nvar x: u8 = 0\nproc mk(b: Ball) -> Ball {\n  n += 1\n  return b\n}\nproc push(b: Ball) {\n  if mk(b) != none {\n    x = 1\n  }\n}\nscene Play {\n  wait 1\n}\nstart Play\n";

#[test]
fn rv217_a_never_none_fix_never_deletes_a_call() {
    let r = fix_one(BUMP, &FixOptions::default());
    assert!(
        after(&r, "a.ldh").contains("mk(b)"),
        "{}",
        after(&r, "a.ldh")
    );
    let r = fix_one(BUMP, &crate::support::all());
    assert!(
        after(&r, "a.ldh").contains("mk(b)"),
        "{}",
        after(&r, "a.ldh")
    );
}

// ---- W-UNREACHABLE after kill and goto --------------------------------------

const AFTER_KILL: &str = "var n: u8 = 0\nactor A 8x8 {\n  kill\n  n = 1\n}\nscene Play {\n  spawn A()\n  wait 2\n}\nstart Play\n";

const AFTER_GOTO: &str =
    "var n: u8 = 0\nscene Play {\n  goto B\n  n = 1\n}\nscene B {\n  wait 2\n}\nstart Play\n";

#[test]
fn rv217_unreachable_after_kill_does_not_run() {
    let before = vars(AFTER_KILL, 3).unwrap();
    let out = fixed(Code::Unreachable, AFTER_KILL);
    assert_eq!(before, vars(&out, 3).unwrap(), "{out}");
}

#[test]
fn rv217_unreachable_after_goto_does_not_run() {
    let before = vars(AFTER_GOTO, 3).unwrap();
    let out = fixed(Code::Unreachable, AFTER_GOTO);
    assert_eq!(before, vars(&out, 3).unwrap(), "{out}");
}

// ---- Fixes that keep meaning, run ----------------------------------------------

/// `is` binds as `==` does, so `go && a is .Idle || n == 3` groups as the
/// comparison did: with `go` false and `n` 3 it holds.
#[test]
fn rv217_union_equality_keeps_its_grouping() {
    let text = "union Act { Idle, Move(by: i8) }\nvar go: bool = false\nvar n: u8 = 3\nvar hit: bool = false\nproc step(a: Act) {\n  hit = go && a == .Idle || n == 3\n}\nscene Play {\n  step(Act.Idle)\n  wait 1\n}\nstart Play\n";
    let out = fixed(Code::UnionEquality, text);
    let meant = text.replace(
        "go && a == .Idle || n == 3",
        "(go && (a is .Idle)) || n == 3",
    );
    assert_eq!(vars(&out, 2).unwrap(), vars(&meant, 2).unwrap(), "{out}");
    assert_eq!(vars(&out, 2).unwrap()["hit"], 1);
}

/// A counted loop's bound is its pass count: the fixed proc runs every
/// pass and the interpreter's bound check never stops it.
#[test]
fn rv217_a_counted_loops_bound_never_binds() {
    for (limit, passes) in [(9, 3), (10, 4)] {
        let text = format!(
            "var s: u8 = 0\nproc f() {{\n  var i: u8 = 0\n  while i < {limit} {{\n    s += 1\n    i += 3\n  }}\n}}\nscene Play {{\n  f()\n  wait 1\n}}\nstart Play\n"
        );
        let out = fixed(Code::LoopUnbounded, &text);
        assert!(out.contains(&format!("max {passes} {{")), "{out}");
        assert_eq!(vars(&out, 2).unwrap()["s"], passes, "{out}");
    }
}

/// A waiting proc called in a `par` branch becomes an awaited task there,
/// and the `par` ends when it does (3 ticks), before `n *= 10`.
#[test]
fn rv217_a_proc_awaited_in_a_par_keeps_its_order() {
    let text = "var n: u8 = 0\nproc hurt() {\n  wait 3\n  n += 1\n}\nscene Play {\n  par {\n    hurt()\n  } with {\n    wait 1\n  }\n  n *= 10\n  wait 10\n}\nstart Play\n";
    let out = fixed(Code::ProcWaits, text);
    assert_eq!(vars(&out, 10).unwrap()["n"], 10, "{out}");
}
