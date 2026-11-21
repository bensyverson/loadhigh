//! `ldh fix`'s core (08 ▸ `ldh fix`; 07 ▸ Verbs): each diagnostic's fix
//! applied, the game re-checked, an edit refused when it adds an error, a
//! later overlapping edit skipped, `--only` a filter and `--all` the switch
//! for suggestions (rulings ▸ Hundred-ninth round 4, Hundred-twenty-first
//! round 6).

use ldh_diag::Code;
use ldh_fix::{FixOptions, Kind, Skip};

use crate::support::{after, all, file, fix_one};

const INOUT: &str = "\
record Car { speed: u8 = 0 }
proc rev(inout car: Car) { car.speed += 1 }
proc go() {
  var me: Car = Car()
  rev(me)
}
";

const LET: &str = "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n";

/// Two assignments to one `let`: two D-LET-REASSIGNED, one edit.
const LET_TWICE: &str = "proc f() {\n  let x: u8 = 1\n  x = 2\n  x = 3\n}\n";

/// A clean game whose local `var` nothing writes: L-VAR-NEVER-MUTATED.
const VAR_NEVER: &str = "\
var total: u8 = 0
proc go() {
  var x: u8 = 1
  total = x
}
";

/// `None → none` is D-UNKNOWN-NAME's default fix, and a u8 cannot hold
/// none: the fix would add D-TYPE-MISMATCH.
const NONE_IN_U8: &str = "var s: u8 = None\n";

/// L-VAR-NEVER-MUTATED's `var → let` and L-UNUSED's `delete var x = ` on
/// one statement.
const OVERLAP: &str = "\
var total: u8 = 0

proc p() -> u8 {
  total += 1
  return total
}

proc go() {
  var x = p()
}
";

/// D-UNKNOWN-NAME's `string → text` is a suggestion.
const STRING: &str = "var s: string = \"hi\"\n";

/// A suggestion that would add D-TYPE-MISMATCH.
const STRING_FIVE: &str = "var s: string = 5\n";

/// D-TASK-NEVER-WAITS: `task → proc` and the `await` at its call, one fix.
const TASK: &str = "\
var total: u16 = 0

task add_coin(n: u8) {
  total += n as u16
}

task go() {
  race { await add_coin(1) } with { wait 1 }
}
";

fn codes(changes: &[ldh_fix::Change]) -> Vec<Code> {
    changes.iter().map(|c| c.code).collect()
}

#[test]
fn inserts_the_ampersand_d_inout_unmarked_asks_for() {
    let r = fix_one(INOUT, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), INOUT.replace("rev(me)", "rev(&me)"));
    assert_eq!(codes(&r.applied), [Code::InoutUnmarked]);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

#[test]
fn makes_a_reassigned_let_a_var() {
    let r = fix_one(LET, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), LET.replace("let", "var"));
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
}

#[test]
fn applies_one_edit_two_diagnostics_share_once() {
    let r = fix_one(LET_TWICE, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), LET_TWICE.replace("let", "var"));
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

#[test]
fn applies_a_lints_fix_in_a_clean_game() {
    let r = fix_one(VAR_NEVER, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), VAR_NEVER.replace("  var x", "  let x"));
    assert_eq!(codes(&r.applied), [Code::VarNeverMutated]);
}

#[test]
fn applies_every_edit_of_one_fix_together() {
    let r = fix_one(TASK, &FixOptions::default());
    let want = TASK
        .replace("task add_coin", "proc add_coin")
        .replace("await add_coin", "add_coin");
    assert_eq!(after(&r, "a.ldh"), want);
    assert_eq!(codes(&r.applied), [Code::TaskNeverWaits]);
    assert_eq!(r.applied[0].edits.len(), 2);
}

#[test]
fn refuses_a_fix_whose_recheck_adds_an_error_and_keeps_the_file() {
    let r = fix_one(NONE_IN_U8, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), NONE_IN_U8);
    assert!(r.applied.is_empty(), "{:?}", r.applied);
    assert_eq!(r.skipped.len(), 1);
    assert_eq!(r.skipped[0].change.code, Code::UnknownName);
    assert_eq!(
        r.skipped[0].why,
        Skip::WouldIntroduce(vec![Code::TypeMismatch])
    );
}

#[test]
fn a_refused_fix_does_not_stop_the_others() {
    let r = ldh_fix::fix(
        &[file("a.ldh", NONE_IN_U8), file("b.ldh", LET)],
        &FixOptions::default(),
    )
    .unwrap();
    assert_eq!(after(&r, "a.ldh"), NONE_IN_U8);
    assert_eq!(after(&r, "b.ldh"), LET.replace("let", "var"));
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
    assert_eq!(r.skipped.len(), 1);
}

#[test]
fn skips_the_later_of_two_overlapping_edits_and_says_which_it_kept() {
    let r = fix_one(OVERLAP, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), OVERLAP.replace("var x", "let x"));
    assert_eq!(codes(&r.applied), [Code::VarNeverMutated]);
    assert_eq!(r.skipped.len(), 1);
    assert_eq!(r.skipped[0].change.code, Code::Unused);
    let Skip::Overlaps { code, at } = &r.skipped[0].why else {
        panic!("{:?}", r.skipped[0].why);
    };
    assert_eq!(*code, Code::VarNeverMutated);
    assert_eq!((at.line, at.col), (9, 3));
}

#[test]
fn the_overlap_resolves_the_same_way_every_run() {
    let first = fix_one(OVERLAP, &FixOptions::default());
    assert_eq!(first.skipped.len(), 1);
    for _ in 0..3 {
        assert_eq!(fix_one(OVERLAP, &FixOptions::default()), first);
    }
}

#[test]
fn only_filters_the_fixes_to_its_codes() {
    let r = ldh_fix::fix(
        &[file("a.ldh", INOUT), file("b.ldh", LET)],
        &FixOptions {
            only: vec![Code::LetReassigned],
            ..FixOptions::default()
        },
    )
    .unwrap();
    assert_eq!(after(&r, "a.ldh"), INOUT);
    assert_eq!(after(&r, "b.ldh"), LET.replace("let", "var"));
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
}

#[test]
fn only_never_promotes_a_suggestion() {
    let r = fix_one(
        STRING,
        &FixOptions {
            only: vec![Code::UnknownName],
            ..FixOptions::default()
        },
    );
    assert_eq!(after(&r, "a.ldh"), STRING);
    assert!(r.applied.is_empty());
    assert_eq!(r.suggestions_left, 1);
}

#[test]
fn only_and_all_apply_that_codes_suggestions() {
    let r = fix_one(
        STRING,
        &FixOptions {
            only: vec![Code::UnknownName],
            all: true,
            ..FixOptions::default()
        },
    );
    assert_eq!(after(&r, "a.ldh"), STRING.replace("string", "text"));
    assert_eq!(r.applied[0].kind, Kind::Suggestion);
}

#[test]
fn only_leaves_other_codes_suggestions_uncounted() {
    let r = ldh_fix::fix(
        &[file("a.ldh", STRING), file("b.ldh", LET)],
        &FixOptions {
            only: vec![Code::LetReassigned],
            ..FixOptions::default()
        },
    )
    .unwrap();
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
    assert_eq!(r.suggestions_left, 0);
}

#[test]
fn without_all_a_suggestion_is_left_and_counted() {
    let r = fix_one(STRING, &FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), STRING);
    assert!(r.applied.is_empty());
    assert_eq!(r.suggestions_left, 1);
}

#[test]
fn all_applies_suggestions_too() {
    let r = fix_one(STRING, &all());
    assert_eq!(after(&r, "a.ldh"), STRING.replace("string", "text"));
    assert_eq!(codes(&r.applied), [Code::UnknownName]);
    assert_eq!(r.applied[0].kind, Kind::Suggestion);
    assert_eq!(r.suggestions_left, 0);
}

#[test]
fn all_with_no_suggestion_applies_the_fixes_alone() {
    let r = fix_one(LET, &all());
    assert_eq!(after(&r, "a.ldh"), LET.replace("let", "var"));
    assert_eq!(codes(&r.applied), [Code::LetReassigned]);
    assert_eq!(r.applied[0].kind, Kind::Fix);
    assert_eq!(r.suggestions_left, 0);
}

#[test]
fn all_still_refuses_a_suggestion_that_adds_an_error() {
    let r = fix_one(STRING_FIVE, &all());
    assert_eq!(after(&r, "a.ldh"), STRING_FIVE);
    assert_eq!(
        r.skipped[0].why,
        Skip::WouldIntroduce(vec![Code::TypeMismatch])
    );
}

#[test]
fn fixes_each_file_of_a_multi_file_game() {
    let car = "record Car { speed: u8 = 0 }\nproc rev(inout car: Car) { car.speed += 1 }\n";
    let go = "proc go() {\n  var me: Car = Car()\n  rev(me)\n  let x: u8 = 1\n  x = 2\n}\n";
    let r = ldh_fix::fix(
        &[file("game/car.ldh", car), file("game/go.ldh", go)],
        &FixOptions::default(),
    )
    .unwrap();
    assert_eq!(after(&r, "game/car.ldh"), car);
    assert_eq!(
        after(&r, "game/go.ldh"),
        go.replace("rev(me)", "rev(&me)").replace("let", "var")
    );
    let changed: Vec<&str> = r.changed().map(|f| f.name.as_str()).collect();
    assert_eq!(changed, ["game/go.ldh"]);
    assert_eq!(r.applied.len(), 2);
}

#[test]
fn a_clean_game_changes_nothing() {
    let clean = "var total: u8 = 0\n";
    let r = fix_one(clean, &all());
    assert_eq!(after(&r, "a.ldh"), clean);
    assert!(r.applied.is_empty() && r.skipped.is_empty());
    assert_eq!(r.changed().count(), 0);
}
