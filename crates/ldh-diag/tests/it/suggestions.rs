//! A suggestion: an edit that changes behavior, so `ldh fix` applies it only
//! when asked for the code with `--only` (08 ▸ Style guide 5). It is carried
//! apart from a fix, so `fixable` still means "`ldh fix` applies this".

use ldh_diag::text::{self, Color};
use ldh_diag::{Code, Diagnostic, FixError, Span, json};

fn span(start: usize, end: usize) -> Span {
    Span {
        file: "t.ldh".to_string(),
        start,
        end,
        line: 3,
        col: 7,
    }
}

fn mismatch() -> Diagnostic {
    Diagnostic::from_catalog(
        Code::TypeMismatch,
        span(10, 11),
        &[
            ("want", "u8"),
            ("place", "var n"),
            ("got", "fx"),
            ("expr", "f"),
        ],
    )
    .unwrap()
    .with_remedy("write round(f) as u8, or f as u8 to floor")
}

#[test]
fn a_suggestion_is_not_a_fix() {
    let d = mismatch()
        .with_suggestion(span(10, 11), "f", "round(f) as u8")
        .unwrap();
    assert!(d.fixes.is_empty());
    assert_eq!(d.suggestions.len(), 1);
    assert_eq!(d.suggestions[0].replacement, "round(f) as u8");
}

#[test]
fn a_suggestion_prints_on_its_own_line() {
    let d = mismatch()
        .with_suggestion(span(10, 11), "f", "round(f) as u8")
        .unwrap();
    assert_eq!(
        text::render(&d, Color::Never),
        "t.ldh:3:7: error[D-TYPE-MISMATCH]: expected u8 in var n, found fx (f)\n  \
         remedy: write round(f) as u8, or f as u8 to floor\n  \
         suggestion: t.ldh:3 f → round(f) as u8\n"
    );
}

#[test]
fn a_suggestion_renders_as_json_and_leaves_fixable_false() {
    let d = mismatch()
        .with_suggestion(span(10, 11), "f", "round(f) as u8")
        .unwrap();
    let out = json::render(&d);
    assert!(out.contains(r#""fixable":false"#), "{out}");
    assert!(
        out.ends_with(concat!(
            r#""fixes":[],"suggestions":[{"span":{"file":"t.ldh","start":10,"end":11,"#,
            r#""line":3,"col":7},"replacement":"round(f) as u8"}]}"#
        )),
        "{out}"
    );
}

#[test]
fn no_suggestion_leaves_the_json_as_it_was() {
    assert!(!json::render(&mismatch()).contains("suggestions"));
}

#[test]
fn a_never_fixable_code_takes_no_suggestion() {
    let d = Diagnostic::new(Code::RomOverflow, span(10, 11), "m");
    assert_eq!(
        d.with_suggestion(span(10, 11), "f", "g").unwrap_err(),
        FixError::NeverFixable {
            code: Code::RomOverflow
        }
    );
}
