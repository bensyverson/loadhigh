//! Review rv228's probes of the interpreter's cut-body stop (commit
//! 31d00c5c, leaf `LbGp2x`): `run_body` now stops a body whose run came
//! back `Waiting` (D-CUT-BODY-WAITS, a checker defect) instead of dropping
//! the rest. A program ldh check accepts must never reach that stop, so
//! these run clean bodies — the ones the rule deliberately leaves alone —
//! and assert the body reaches its end.

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// The `m` a run of `src` ends with, over `ticks`.
fn last_m(src: &str, ticks: u32) -> i64 {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let records = run(&files, &input(ticks, &[])).expect("runs");
    let last = records.last().expect("a record");
    last.vars["m"]
}

/// A `suspend` is not a wait: its own issue and body run between the
/// cut's ticks, and the rest of the body still runs after it.
#[test]
fn a_cut_body_with_a_suspend_runs_to_its_end() {
    let src = "var m: u8 = 0\nscene S {\n  wait 1\n  cut {\n    m = 1\n    suspend others { m = 2 }\n    m = 3\n  }\n  m = 4\n  loop { yield }\n}\nstart S\n";
    assert_eq!(last_m(src, 4), 4);
}

/// A `suspend others` in a cut body under the cut's own (other-owner)
/// suspension still issues, as it does in a proc body.
#[test]
fn a_cut_body_under_a_suspend_others_issues_its_own() {
    let src = "var m: u8 = 0\nscene S {\n  suspend others {\n    wait 1\n    cut {\n      suspend others { m = 2 }\n      m = 3\n    }\n  }\n  m = 4\n  loop { yield }\n}\nstart S\n";
    assert_eq!(last_m(src, 6), 4);
}

/// A `goto` in the body: the rest of the body is the new scene's, and the
/// stop is the goto's, not a wait's.
#[test]
fn a_goto_in_a_cut_body_still_changes_the_scene() {
    let src = "var m: u8 = 0\nscene S {\n  wait 1\n  cut {\n    m = 1\n    goto T\n    m = 2\n  }\n  m = 3\n  loop { yield }\n}\nscene T {\n  m = 9\n  loop { yield }\n}\nstart S\n";
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let records = run(&files, &input(4, &[])).expect("runs");
    let last = records.last().expect("a record");
    assert_eq!(last.scene, "T");
    assert_eq!(last.vars["m"], 9);
}

/// A `return` in a body leaves only the body (Errata 406), not the task.
#[test]
fn a_return_in_a_cut_body_leaves_the_body_only() {
    let src = "var m: u8 = 0\ntask t() {\n  cut {\n    m = 1\n    return\n    m = 2\n  }\n  m = 3\n}\nscene S {\n  await t()\n  m = 4\n  loop { yield }\n}\nstart S\n";
    assert_eq!(last_m(src, 4), 4);
}
