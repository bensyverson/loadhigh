//! The user errors the elaborator once refused only as D-CHECKER-GAP
//! (review rv75a F2's `Elab::elsewhere` sites; leaf `n3OK3g`), now given a
//! code: a keyword or text pattern of another type (D-TYPE-MISMATCH,
//! worded by where the pattern stands), a `suspend` of a name nothing
//! declares (D-UNKNOWN-NAME) or of a name that is no pool or kind
//! (D-TYPE-MISMATCH), and a record's name read as a value
//! (D-TYPE-AS-VALUE). What each newly reaches: a report beside another
//! error, where `elsewhere` said nothing; a sub-pattern; an Unknown
//! scrutinee, which must stay poison; and a name already reported.

use ldh_diag::Diagnostic;

fn check(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn shown(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            let remedy = d.remedy.as_deref().unwrap_or("");
            format!("{}: {} | {remedy}", d.code.name(), d.message)
        })
        .collect()
}

/// `src` gives exactly `want`, each `CODE: message | remedy`.
fn gives(src: &str, want: &[&str]) {
    assert_eq!(shown(&check(src)), want, "{src}");
}

/// A refused statement put beside a case: an error elsewhere, which once
/// left `elsewhere` silent.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";
const OTHER_SAYS: &str = "D-TYPE-MISMATCH: expected u8 in local x, found bool (true) | write true as u8, or change the declaration";

#[test]
fn a_keyword_pattern_of_another_type_in_an_if_let_is_worded_so() {
    gives(
        "union A { Hit(n: u8), Miss }\nproc p(a: A) {\n  if let .Hit(true) = a {\n  }\n}\n",
        &[
            "D-TYPE-MISMATCH: expected u8 in an if let pattern, found bool (true) | convert it (as), or change the declaration",
        ],
    );
}

#[test]
fn a_text_pattern_in_a_guard_let_is_worded_so() {
    gives(
        "union A { Hit(n: u8), Miss }\nproc p(a: A) {\n  guard let .Hit(\"hi\") = a else { return }\n}\n",
        &[
            "D-TYPE-MISMATCH: expected u8 in a guard let pattern, found text (\"hi\") | convert it (as), or change the declaration",
        ],
    );
}

#[test]
fn a_keyword_pattern_of_another_type_is_reported_beside_another_error() {
    let src = format!(
        "{OTHER}proc p(x: u8) {{\n  match x {{\n    true => {{}}\n    _ => {{}}\n  }}\n}}\n"
    );
    gives(
        &src,
        &[
            OTHER_SAYS,
            "D-TYPE-MISMATCH: expected u8 in a match pattern, found bool (true) | convert it (as), or change the declaration",
        ],
    );
}

#[test]
fn a_keyword_pattern_of_its_own_type_is_clean() {
    gives(
        "proc p(x: bool) {\n  match x {\n    true => {}\n    _ => {}\n  }\n}\n",
        &[],
    );
}

#[test]
fn a_pattern_against_an_unknown_scrutinee_is_poison() {
    let ds = check(
        "proc p() {\n  match zork {\n    true => {}\n    \"hi\" => {}\n    _ => {}\n  }\n}\n",
    );
    let codes: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["D-UNKNOWN-NAME"], "{:?}", shown(&ds));
}

#[test]
fn a_suspended_name_nothing_declares_suggests_the_nearest() {
    gives(
        "actor Walker 8x8 {\n  wait 1\n}\npool walkers: Walker[2]\nscene Main {\n  suspend walker {\n    wait 1\n  }\n}\n",
        &[
            "D-UNKNOWN-NAME: walker is not declared; nearest: Walker, walkers | declare it, or fix the spelling",
        ],
    );
}

#[test]
fn a_suspended_name_nothing_declares_is_reported_once_beside_another_error() {
    let src = format!("{OTHER}scene Main {{\n  suspend zork {{\n    wait 1\n  }}\n}}\n");
    gives(
        &src,
        &[
            OTHER_SAYS,
            "D-UNKNOWN-NAME: zork is not declared | declare it, or fix the spelling",
        ],
    );
}

#[test]
fn a_suspended_local_is_a_mismatch_naming_its_type() {
    gives(
        "scene Main {\n  let q: u16 = 3\n  suspend q {\n    wait 1\n  }\n}\n",
        &[
            "D-TYPE-MISMATCH: expected a pool or a kind in suspend, found u16 (q) | convert it (as), or change the declaration",
        ],
    );
}

#[test]
fn a_suspended_proc_is_a_mismatch_naming_what_it_is() {
    gives(
        "proc z() {\n}\nscene Main {\n  suspend z {\n    wait 1\n  }\n}\n",
        &[
            "D-TYPE-MISMATCH: expected a pool or a kind in suspend, found proc (z) | convert it (as), or change the declaration",
        ],
    );
}

#[test]
fn a_suspended_pool_and_kind_are_clean() {
    gives(
        "actor Walker 8x8 {\n  wait 1\n}\npool walkers: Walker[2]\nactor Boss 8x8 {\n  wait 1\n}\nscene Main {\n  suspend walkers, Boss {\n    wait 1\n  }\n}\n",
        &[],
    );
}

#[test]
fn a_records_name_read_as_a_value_is_type_as_value() {
    gives(
        "record R { a: u8 }\nproc p() {\n  let e = R\n}\n",
        &["D-TYPE-AS-VALUE: R is the record R, a type, not a value | construct one, R()"],
    );
}

#[test]
fn an_imported_records_name_read_as_a_value_is_reported_beside_another_error() {
    let src = format!("use std.sound {{ Env }}\n{OTHER}proc p() {{\n  let e = Env\n}}\n");
    gives(
        &src,
        &[
            OTHER_SAYS,
            "D-TYPE-AS-VALUE: Env is the record Env, a type, not a value | construct one, Env()",
        ],
    );
}

#[test]
fn a_record_constructed_is_still_clean() {
    gives(
        "use std.sound { Env }\nrecord R { a: u8 }\nproc p() {\n  let e = Env()\n  let r = R(a: 1)\n}\n",
        &[],
    );
}
