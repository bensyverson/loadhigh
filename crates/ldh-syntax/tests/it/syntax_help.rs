//! D-SYNTAX's remedy names the `ldh help` topic for the construct being
//! parsed, not a design part an agent working with `ldh` does not have
//! (rulings ▸ Hundred-twenty-first round 8; the diagnostics audit ▸
//! Spellings and syntax); and its slips each say what LoadHigh writes.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

fn syntax(src: &str) -> Diagnostic {
    let parse = check("t.ldh", src);
    parse
        .errors()
        .iter()
        .find(|d| d.code == Code::Syntax)
        .unwrap_or_else(|| panic!("{src:?}: no D-SYNTAX in {:?}", parse.errors()))
        .clone()
}

fn remedy(src: &str) -> String {
    syntax(src).remedy.unwrap_or_default()
}

#[test]
fn in_a_proc_it_names_scripts() {
    assert_eq!(
        remedy("proc f() {\n  x = = 1\n}\n"),
        "rewrite it as ldh help scripts shows"
    );
}

#[test]
fn in_a_wait_it_names_waiting() {
    assert_eq!(
        remedy("scene Play {\n  wait until )\n}\n"),
        "rewrite it as ldh help waiting shows"
    );
}

#[test]
fn in_a_handler_it_names_events() {
    assert_eq!(
        remedy("actor A 8x8 {\n  on hit B ) { }\n}\n"),
        "rewrite it as ldh help events shows"
    );
}

#[test]
fn in_a_record_it_names_types() {
    assert_eq!(
        remedy("record R { x: u8 = = 1 }\n"),
        "rewrite it as ldh help types shows"
    );
}

#[test]
fn in_a_scenes_own_statement_it_names_scenes() {
    assert_eq!(
        remedy("scene Play {\n  x = = 1\n}\n"),
        "rewrite it as ldh help scenes shows"
    );
}

#[test]
fn outside_any_construct_it_names_the_primer() {
    assert_eq!(remedy(") \n"), "rewrite it as ldh help shows");
}

#[test]
fn an_unterminated_string_names_text() {
    assert_eq!(
        remedy("var s: text = \"hi\n"),
        "rewrite it as ldh help text shows"
    );
}

#[test]
fn elif_says_else_if() {
    let d = syntax("var x: u8 = 0\nproc f() {\n  if x == 1 {\n  } elif x == 2 {\n  }\n}\n");
    assert_eq!(
        d.message,
        "unexpected `elif`; expected else if: LoadHigh has no elif"
    );
    assert_eq!(d.remedy.as_deref(), Some("write else if"));
}

#[test]
fn plus_plus_says_plus_equals() {
    let d = syntax("var x: u8 = 0\nproc f() {\n  x++\n}\n");
    assert_eq!(
        d.message,
        "unexpected `++`; expected += 1: LoadHigh has no ++"
    );
    assert_eq!(d.remedy.as_deref(), Some("write += 1"));
}

#[test]
fn an_assignment_as_a_condition_says_compare() {
    let d = syntax("var x: u8 = 0\nproc f() {\n  if x = 1 {\n  }\n}\n");
    assert_eq!(
        d.message,
        "unexpected `=`; expected == to compare: = assigns"
    );
    assert_eq!(d.remedy.as_deref(), Some("write =="));
}

#[test]
fn a_compare_in_a_let_says_bind() {
    let d = syntax("proc f() {\n  let y == 1\n}\n");
    assert_eq!(
        d.message,
        "unexpected `==`; expected = to bind: == compares"
    );
    assert_eq!(d.remedy.as_deref(), Some("write ="));
}

#[test]
fn triple_equals_says_double() {
    let d = syntax("var x: u8 = 0\nproc f() {\n  if x === 1 {\n  }\n}\n");
    assert_eq!(
        d.message,
        "unexpected `===`; expected ==: LoadHigh has no ==="
    );
    assert_eq!(d.remedy.as_deref(), Some("write =="));
}
