//! Template filling, and building a diagnostic from 08's wording.

use ldh_diag::{Code, Diagnostic, FillError, Span, TemplateError, fill};

fn at() -> Span {
    Span {
        file: "a.ldh".to_string(),
        start: 0,
        end: 1,
        line: 1,
        col: 1,
    }
}

#[test]
fn fill_replaces_each_hole() {
    assert_eq!(
        fill("{a} and {b_2}, then {a}", &[("a", "x"), ("b_2", "y")]),
        Ok("x and y, then x".to_string())
    );
}

#[test]
fn fill_leaves_braces_that_are_not_holes() {
    let t = "if leading { … } and {atk * 2} and while c max 8 { }";
    assert_eq!(fill(t, &[]), Ok(t.to_string()));
}

#[test]
fn fill_reads_doubled_braces_as_literal() {
    assert_eq!(
        fill("hole {{{e}}} and {{a}}", &[("e", "atk * 2")]),
        Ok("hole {atk * 2} and {a}".to_string())
    );
}

#[test]
fn fill_keeps_text_that_is_not_ascii() {
    assert_eq!(
        fill("emit {e} → ±{n} × é", &[("e", "Hit"), ("n", "1")]),
        Ok("emit Hit → ±1 × é".to_string())
    );
}

#[test]
fn fill_does_not_fill_holes_inside_values() {
    assert_eq!(fill("{a}", &[("a", "{b}")]), Ok("{b}".to_string()));
}

#[test]
fn fill_reports_a_missing_argument() {
    assert_eq!(
        fill("task {task} waits", &[("name", "x")]),
        Err(FillError::MissingArg("task".to_string()))
    );
}

#[test]
fn from_catalog_fills_message_and_remedy() {
    let d = Diagnostic::from_catalog(
        Code::TaskWithoutAwait,
        at(),
        &[("task", "jump"), ("call", "jump(2)")],
    )
    .unwrap();
    assert_eq!(
        d.message,
        "jump is a task; calling it without await discards its waits"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write await jump(2), or make jump a proc")
    );
    assert_eq!(d.severity, Code::TaskWithoutAwait.severity());
    assert!(d.fixes.is_empty() && d.secondary.is_empty() && d.item.is_none());
}

/// D-FN-IMPURE's wording for a write the checker cannot place is the
/// catalog's second template, not a clause appended in ldh-check (08 ▸
/// D-FN-IMPURE, Revision 97).
#[test]
fn fn_impure_names_an_unplaced_write_by_its_second_template() {
    let d = Diagnostic::from_catalog_also(
        Code::FnImpure,
        at(),
        &[("fn_name", "w"), ("field", "j.hp"), ("line", "18")],
    )
    .unwrap();
    assert_eq!(
        d.message,
        "fn w writes field j.hp at :18; the checker cannot tell what j.hp refers to here, so it counts as a write beyond the fn"
    );
}

#[test]
fn from_catalog_names_the_missing_hole() {
    assert_eq!(
        Diagnostic::from_catalog(Code::TaskWithoutAwait, at(), &[("task", "jump")]),
        Err(TemplateError::MissingArg {
            code: Code::TaskWithoutAwait,
            name: "call".to_string()
        })
    );
}

#[test]
fn new_takes_the_message_given_and_the_default_severity() {
    let d = Diagnostic::new(Code::Unreachable, at(), "return at :4 ends the block")
        .with_remedy("delete it");
    assert_eq!(d.message, "return at :4 ends the block");
    assert_eq!(d.remedy.as_deref(), Some("delete it"));
    assert_eq!(d.severity, ldh_diag::Severity::Warning);
}

#[test]
fn fill_rejects_an_argument_no_hole_names() {
    assert_eq!(
        fill("task {task}", &[("task", "a"), ("tsak", "b")]),
        Err(FillError::UnusedArg("tsak".to_string()))
    );
}

#[test]
fn fill_rejects_an_argument_given_twice() {
    assert_eq!(
        fill("task {task}", &[("task", "a"), ("task", "b")]),
        Err(FillError::DuplicateArg("task".to_string()))
    );
}

#[test]
fn fill_rejects_a_hole_with_an_uppercase_name() {
    assert_eq!(
        fill("{Task} waits", &[]),
        Err(FillError::MalformedHole("{Task}".to_string()))
    );
}

#[test]
fn fill_rejects_a_hole_with_a_hyphenated_name() {
    assert_eq!(
        fill("{task-name} waits", &[("task_name", "a")]),
        Err(FillError::MalformedHole("{task-name}".to_string()))
    );
}

#[test]
fn from_catalog_rejects_an_argument_neither_template_names() {
    assert_eq!(
        Diagnostic::from_catalog(
            Code::TaskNeverWaits,
            at(),
            &[("task", "a"), ("nonsense", "z")]
        ),
        Err(TemplateError::UnusedArg {
            code: Code::TaskNeverWaits,
            name: "nonsense".to_string()
        })
    );
}

#[test]
fn from_catalog_rejects_an_argument_given_twice() {
    assert_eq!(
        Diagnostic::from_catalog(Code::TaskNeverWaits, at(), &[("task", "a"), ("task", "b")]),
        Err(TemplateError::DuplicateArg {
            code: Code::TaskNeverWaits,
            name: "task".to_string()
        })
    );
}

/// W-INDEX-UNCHECKED read `against level' 64 entries` for an array whose
/// name ends in no `s` (diagnostics audit ▸ Part 1, leaf `8nOxFM`).
#[test]
fn index_unchecked_reads_right_for_any_array_name() {
    let d = Diagnostic::from_catalog(
        Code::IndexUnchecked,
        at(),
        &[("array", "level"), ("index", "i"), ("len", "64")],
    )
    .unwrap();
    assert_eq!(
        d.message,
        "level[i]: i is a u16, and the ROM does not check it against the 64 entries of level"
    );
}
