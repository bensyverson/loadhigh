//! The edits a fix carries: how the text rendering's `fix:` line prints them
//! (S6's tested format, `fixtures/diagnostics/s6/diagnostics.md` ▸ The ten programs,
//! rendered) and what [`Diagnostic::with_fix`] refuses.

use ldh_diag::text::{self, Color};
use ldh_diag::{Code, Diagnostic, FixError, Fixability, Span, json};

fn span(file: &str, start: usize, end: usize, line: u32, col: u32) -> Span {
    Span {
        file: file.to_string(),
        start,
        end,
        line,
        col,
    }
}

/// The `fix:` line of a rendering, if it has one.
fn fix_line(d: &Diagnostic) -> Option<String> {
    text::render(d, Color::Never)
        .lines()
        .find(|l| l.starts_with("  fix: "))
        .map(str::to_string)
}

#[test]
fn s6_program_01_two_edits_share_one_line() {
    let d = Diagnostic::new(Code::TaskNeverWaits, span("01.ldh", 90, 94, 8, 1), "m")
        .with_fix(span("01.ldh", 90, 94, 8, 1), "task", "proc")
        .unwrap()
        .with_fix(span("01.ldh", 200, 205, 15, 3), "await", "")
        .unwrap();
    assert_eq!(
        fix_line(&d).as_deref(),
        Some("  fix: 01.ldh:8 task → proc; 01.ldh:15 delete await")
    );
}

/// The checker deletes `await ` with its space, so the next token closes
/// up; the line shows the word and never ends in a space (the CLI audit's
/// trailing-space observation).
#[test]
fn a_deletion_with_trailing_space_prints_no_trailing_space() {
    let d = Diagnostic::new(Code::TaskNeverWaits, span("01.ldh", 90, 94, 8, 1), "m")
        .with_fix(span("01.ldh", 90, 94, 8, 1), "task", "proc")
        .unwrap()
        .with_fix(span("01.ldh", 200, 206, 15, 3), "await ", "")
        .unwrap();
    assert_eq!(
        fix_line(&d).as_deref(),
        Some("  fix: 01.ldh:8 task → proc; 01.ldh:15 delete await")
    );
    let d = Diagnostic::new(Code::TaskNeverWaits, span("01.ldh", 200, 206, 15, 3), "m")
        .with_fix(span("01.ldh", 200, 206, 15, 3), "await ", "")
        .unwrap()
        .with_fix(span("01.ldh", 90, 94, 8, 1), "task", "proc")
        .unwrap();
    assert_eq!(
        fix_line(&d).as_deref(),
        Some("  fix: 01.ldh:15 delete await; 01.ldh:8 task → proc")
    );
}

#[test]
fn s6_program_09_a_line_break_in_the_old_text_prints_as_backslash_n() {
    let old = "}\n    else";
    let d = Diagnostic::new(Code::ElseOnNewLine, span("09.ldh", 150, 160, 13, 5), "m")
        .with_fix(span("09.ldh", 140, 140 + old.len(), 12, 3), old, "} else")
        .unwrap();
    assert_eq!(
        fix_line(&d).as_deref(),
        Some(r"  fix: 09.ldh:12 }\n    else → } else")
    );
}

#[test]
fn s6_program_10_a_replacement() {
    let d = Diagnostic::new(Code::LogicSpelling, span("10.ldh", 80, 83, 9, 23), "m")
        .with_fix(span("10.ldh", 80, 83, 9, 23), "and", "&&")
        .unwrap();
    assert_eq!(fix_line(&d).as_deref(), Some("  fix: 10.ldh:9 and → &&"));
}

#[test]
fn an_insertion_prints_its_column_since_no_old_text_places_it() {
    let at = span("a.ldh", 30, 30, 4, 12);
    let d = Diagnostic::new(Code::PatternMissingPayload, at.clone(), "m")
        .with_fix(at, "", "(_)")
        .unwrap();
    assert_eq!(
        fix_line(&d).as_deref(),
        Some("  fix: a.ldh:4:12 insert (_)")
    );
}

#[test]
fn edit_text_prints_as_written_not_quoted_or_escaped() {
    let at = span("a.ldh", 0, 1, 1, 1);
    let d = Diagnostic::new(Code::TaskNeverWaits, at.clone(), "m")
        .with_fix(at, "e", "e\u{301}")
        .unwrap();
    assert_eq!(fix_line(&d).as_deref(), Some("  fix: a.ldh:1 e → e\u{301}"));
}

#[test]
fn a_code_that_is_never_fixable_refuses_a_fix() {
    assert_eq!(Code::RomOverflow.fixability(), Fixability::Never);
    let at = span("a.ldh", 0, 6, 4, 3);
    assert_eq!(
        Diagnostic::new(Code::RomOverflow, at.clone(), "m").with_fix(at, "return", ""),
        Err(FixError::NeverFixable {
            code: Code::RomOverflow
        })
    );
}

#[test]
fn old_text_must_be_as_long_as_its_span() {
    let at = span("a.ldh", 0, 4, 1, 1);
    assert_eq!(
        Diagnostic::new(Code::TaskNeverWaits, at.clone(), "m").with_fix(at, "tas", "proc"),
        Err(FixError::OldTextLength {
            span_bytes: 4,
            old_bytes: 3
        })
    );
}

#[test]
fn an_edit_that_changes_nothing_is_refused() {
    let at = span("a.ldh", 0, 0, 1, 1);
    assert_eq!(
        Diagnostic::new(Code::TaskNeverWaits, at.clone(), "m").with_fix(at, "", ""),
        Err(FixError::NoChange)
    );
}

/// A fix set on the public field, past `with_fix`, on a code 08 never fixes
/// is a bug in the emitting check; rendering catches it in debug builds.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "never fixable")]
fn json_refuses_a_fix_on_a_never_fixable_code() {
    let at = span("a.ldh", 0, 6, 4, 3);
    let mut d = Diagnostic::new(Code::RomOverflow, at.clone(), "m");
    d.fixes = Diagnostic::new(Code::TaskNeverWaits, at.clone(), "m")
        .with_fix(at, "return", "")
        .unwrap()
        .fixes;
    json::render(&d);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "never fixable")]
fn text_refuses_a_fix_on_a_never_fixable_code() {
    let at = span("a.ldh", 0, 6, 4, 3);
    let mut d = Diagnostic::new(Code::RomOverflow, at.clone(), "m");
    d.fixes = Diagnostic::new(Code::TaskNeverWaits, at.clone(), "m")
        .with_fix(at, "return", "")
        .unwrap()
        .fixes;
    text::render(&d, Color::Never);
}
