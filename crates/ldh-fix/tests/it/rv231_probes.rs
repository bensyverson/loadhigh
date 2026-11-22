//! Review rv231's probes of `ldh fix` on D-VARIABLE-FONT-NO-WAIT's proc fix
//! (85d97f3c, leaf `P3NNI4`): a fix that `ldh fix` applies leaves no
//! D-VARIABLE-FONT-NO-WAIT and checks clean.
//!
//! A proc whose call stands in a `finally` or a cut body cannot become a
//! task awaited there (D-FINALLY-EFFECT, D-CUT-BODY-WAITS), and converting
//! a proc that holds a text in a nested cut body or finally leaves that
//! text refused, so neither offers a fix.

use ldh_check::{CheckOptions, SourceFile};
use ldh_diag::Code;
use ldh_fix::FixOptions;

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\n";

/// The errors in `text`, as one file `a.ldh`.
fn errors(text: &str) -> Vec<&'static str> {
    let sources = [SourceFile {
        name: "a.ldh".to_owned(),
        text: text.to_owned(),
    }];
    ldh_check::check_sources(&sources, &CheckOptions::default())
        .expect("the target settles")
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

/// `src` fixed, asserting `ldh fix` made no change at all: every offered
/// fix would leave an error behind.
#[track_caller]
fn unchanged(src: &str) {
    let r = crate::support::fix_one(src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh");
    assert!(r.applied.is_empty(), "applied: {:?}", r.applied);
    assert!(r.skipped.is_empty(), "skipped: {:?}", r.skipped);
    assert_eq!(after, src, "the source changed");
}

/// The call is in a scene's `finally`: the fix's `await` there would be
/// D-FINALLY-EFFECT, so the remedy alone is offered and nothing is fixed.
#[test]
fn a_call_in_a_finally_leaves_the_fix_to_the_author() {
    let src = format!(
        "{FONT}proc show_end() {{\n  text \"Game over\" at (0, 0) font talk\n}}\nscene S {{\n  race {{\n    wait 40\n  }} with {{\n    wait press a\n  }} finally {{\n    show_end()\n  }}\n}}\n"
    );
    unchanged(&src);
}

/// The same with the call in a cut body: the `await` would be
/// D-CUT-BODY-WAITS.
#[test]
fn a_call_in_a_cut_body_leaves_the_fix_to_the_author() {
    let src = format!(
        "{FONT}var m: u8 = 0\nproc show_end() {{\n  text \"Game over\" at (0, 0) font talk\n}}\nscene S {{\n  cut {{\n    show_end()\n  }}\n  loop {{ yield }}\n}}\n"
    );
    unchanged(&src);
}

/// The text is in a cut body nested in the proc: the cut body's diagnostic
/// carries no fix, and D-PROC-WAITS's shared fix is withheld too, since
/// converting the proc leaves the text refused.
#[test]
fn a_nested_cut_body_in_a_proc_leaves_no_fix() {
    let src = format!(
        "{FONT}var m: u8 = 0\nproc show() {{\n  cut {{\n    text \"a\" at (0, 0) font talk\n  }}\n}}\nscene S {{\n  show()\n  loop {{ yield }}\n}}\n"
    );
    unchanged(&src);
    assert!(
        errors(&src).contains(&"D-VARIABLE-FONT-NO-WAIT"),
        "{:?}",
        errors(&src)
    );
    // The shared proc→task fix is offered to D-PROC-WAITS too, and it is
    // withheld here: converting the proc leaves the text refused.
    assert!(errors(&src).contains(&"D-PROC-WAITS"), "{:?}", errors(&src));
}

/// The same for a finally nested in the proc.
#[test]
fn a_nested_finally_in_a_proc_leaves_no_fix() {
    let src = format!(
        "{FONT}proc show() {{\n  race {{\n    wait 40\n  }} with {{\n    wait press a\n  }} finally {{\n    text \"a\" at (0, 0) font talk\n  }}\n}}\nscene S {{\n  show()\n  loop {{ yield }}\n}}\n"
    );
    unchanged(&src);
}

/// A proc whose calls can await is still fixed: the task, awaited at its
/// call, and the fixed game checks clean.
#[test]
fn a_proc_whose_calls_can_await_is_fixed_clean() {
    let src = format!(
        "{FONT}proc show_end() {{\n  text \"Game over\" at (0, 0) font talk\n}}\nscene Play {{\n  show_end()\n}}\n"
    );
    let fixed = crate::support::fixed_clean(Code::VariableFontNoWait, &src);
    assert_eq!(
        fixed,
        src.replace("proc show_end", "task show_end")
            .replace("  show_end()", "  await show_end()")
    );
}
