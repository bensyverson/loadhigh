//! Rulings ▸ Twenty-ninth round, syntax side, as
//! scripts/test_ldh_grammar_twenty_ninth.py pins it for the Python checker:
//! a table row's cell may be `.member` (1, open question 40); the test
//! statement that loads a save is `sav "file"`, and `sram "file"` in a test
//! is D-SAV-SPELLING, fixed to `sav` (6, open question 56).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

const FOES: &str = "enum Dir { up, down, left, right }\nrecord Foe { hp: u8, facing: Dir }\ntable foes: Foe (hp, facing) {\n";

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

/// The one error `src` has; it must have exactly one.
#[track_caller]
fn only_error(src: &str) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    errs.into_iter().next().unwrap()
}

/// `src` with every fix of every error applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn test_block(stmt: &str) -> String {
    format!("scene Title {{\n}}\ntest t \"loads\" in Title {{\n  {stmt}\n}}\n")
}

// ---- `.member` in a table cell (ruling 1) ----------------------------------

#[test]
fn a_cell_may_be_an_implicit_member() {
    assert_parses(&format!("{FOES}  SLIME: 12 .left\n  BAT: 3 .up\n}}\n"));
}

#[test]
fn an_implicit_member_cell_stands_in_a_parenthesized_cell() {
    assert_parses(&format!("{FOES}  SLIME: 12 (.left)\n}}\n"));
}

#[test]
fn a_dot_touching_the_cell_before_is_still_a_field_access() {
    let d = only_error(&format!("{FOES}  SLIME: 12.left\n}}\n"));
    assert_eq!(d.code, Code::Syntax);
}

#[test]
fn a_dot_with_no_name_in_a_cell_is_refused() {
    let d = only_error(&format!("{FOES}  SLIME: 12 .\n}}\n"));
    assert_eq!(d.code, Code::Syntax);
}

// ---- `sav "file"` (ruling 6) -----------------------------------------------

#[test]
fn sav_loads_a_save_in_a_test() {
    assert_parses(&test_block("sav \"fixtures/one.sav\""));
}

#[test]
fn sram_in_a_test_is_sav_spelling_at_the_word_and_fixed_to_sav() {
    let src = test_block("sram \"fixtures/one.sav\"");
    let d = only_error(&src);
    assert_eq!(d.code, Code::SavSpelling);
    assert_eq!((d.primary.line, d.primary.col), (4, 3));
    assert_eq!(d.message, "sram is spelled sav in a test");
    assert_eq!(fixed(&src), test_block("sav \"fixtures/one.sav\""));
}

#[test]
fn the_slip_recovers_so_the_next_statement_still_parses() {
    let src = test_block("sram \"one.sav\"\n  tick 3\n  tick =");
    let errs = errors(&src);
    let codes: Vec<Code> = errs.iter().map(|d| d.code).collect();
    assert_eq!(codes[0], Code::SavSpelling, "{errs:#?}");
    assert_eq!(errs.len(), 2, "{errs:#?}");
}

#[test]
fn sav_is_an_ordinary_name_outside_a_test() {
    assert_parses("proc p() {\n  let sav = 3\n  let sram = sav\n}\n");
}

#[test]
fn sram_as_a_name_in_a_test_is_not_a_slip() {
    assert_parses(&test_block("set sram = 1"));
}

#[test]
fn sav_written_as_a_name_in_a_test_is_keyword_as_name() {
    let d = only_error(&test_block("sav = 1"));
    assert_eq!(d.code, Code::KeywordAsName);
}

#[test]
fn sram_outside_a_test_is_a_plain_syntax_error() {
    let d = only_error("proc p() {\n  sram \"x.sav\"\n}\n");
    assert_eq!(d.code, Code::Syntax);
}
