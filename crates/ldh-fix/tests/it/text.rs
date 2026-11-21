//! The report `ldh fix` prints: one line per edit, `file:line old → new`
//! in ldh-diag's edit forms with its code, a skipped edit saying why, and
//! without `--all` the count of suggestions left (08 ▸ `ldh fix`; rulings
//! ▸ Hundred-ninth round 4).

use ldh_fix::FixOptions;

use crate::support::{all, file, fix_one};

#[test]
fn an_applied_fix_prints_its_edit_and_code() {
    let r = fix_one(
        "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(r.text(), "a.ldh:2 let → var (D-LET-REASSIGNED)\n");
}

#[test]
fn an_insertion_prints_its_column() {
    let r = fix_one(
        "record Car { speed: u8 = 0 }\nproc rev(inout car: Car) { car.speed += 1 }\n\
         proc go() {\n  var me: Car = Car()\n  rev(me)\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(r.text(), "a.ldh:5:7 insert & (D-INOUT-UNMARKED)\n");
}

#[test]
fn each_edit_of_a_fix_has_its_line() {
    let r = fix_one(
        "task add_coin() {\n}\ntask go() {\n  race { await add_coin() } with { wait 1 }\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(
        r.text(),
        "a.ldh:1 task → proc (D-TASK-NEVER-WAITS)\n\
         a.ldh:4 delete await (D-TASK-NEVER-WAITS)\n"
    );
}

#[test]
fn a_refused_fix_says_what_it_would_introduce() {
    let r = fix_one("var s: u8 = None\n", &FixOptions::default());
    assert_eq!(
        r.text(),
        "a.ldh:1 None → none (D-UNKNOWN-NAME) skipped: would introduce D-TYPE-MISMATCH\n"
    );
}

#[test]
fn an_overlapping_edit_names_the_edit_it_lost_to() {
    let r = fix_one(
        "var total: u8 = 0\n\nproc p() -> u8 {\n  total += 1\n  return total\n}\n\n\
         proc go() {\n  var x = p()\n}\n",
        &FixOptions::default(),
    );
    assert_eq!(
        r.text(),
        "a.ldh:9 var → let (L-VAR-NEVER-MUTATED)\n\
         a.ldh:9 delete var x = (L-UNUSED) skipped: overlaps the L-VAR-NEVER-MUTATED edit at \
         a.ldh:9:3\n"
    );
}

#[test]
fn without_all_one_suggestion_left_is_hinted() {
    let r = fix_one("var s: string = \"hi\"\n", &FixOptions::default());
    assert_eq!(
        r.text(),
        "1 suggestion not applied; ldh fix --all applies it\n"
    );
}

#[test]
fn without_all_several_suggestions_left_are_counted() {
    let r = ldh_fix::fix(
        &[
            file("a.ldh", "var s: string = \"hi\"\n"),
            file("b.ldh", "var t: string = \"ho\"\n"),
        ],
        &FixOptions::default(),
    )
    .unwrap();
    assert_eq!(
        r.text(),
        "2 suggestions not applied; ldh fix --all applies them\n"
    );
}

#[test]
fn an_applied_suggestion_says_so_and_no_hint_follows() {
    let r = fix_one("var s: string = \"hi\"\n", &all());
    assert_eq!(
        r.text(),
        "a.ldh:1 string → text (D-UNKNOWN-NAME suggestion)\n"
    );
}

#[test]
fn nothing_to_fix_prints_nothing() {
    let r = fix_one("var total: u8 = 0\n", &FixOptions::default());
    assert_eq!(r.text(), "");
}
