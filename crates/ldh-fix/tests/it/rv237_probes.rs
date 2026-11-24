//! Review rv237's probes of the shared proc→task fix `ldh fix` applies
//! (7084497e, 210e6f5b).
//!
//! F1's evidence: `ldh fix` lands no fix for a proc whose only call no
//! body holds (a raster band), though the pass's `calls_that_cannot_await`
//! cannot see the call and would allow one: the fix's own "would introduce"
//! check refuses it (D-CHECKER-GAP in the fixed program). Only the remedy
//! is wrong there (rv237_probes.rs in ldh-check).
//!
//! D-PROC-WAITS's guard (08 Revision 1375) withholds the same fix where a
//! call stands in a cut body or a finally; U21's rv231 probes pin it for
//! D-VARIABLE-FONT-NO-WAIT only, so these pin it for D-PROC-WAITS.

use ldh_check::{CheckOptions, SourceFile};
use ldh_fix::FixOptions;

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\n";

fn errors(text: &str) -> Vec<String> {
    let sources = [SourceFile {
        name: "a.ldh".to_owned(),
        text: text.to_owned(),
    }];
    ldh_check::check_sources(&sources, &CheckOptions::default())
        .expect("the target settles")
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// `src` after `ldh fix`, with the changes it made.
fn fixed(src: &str) -> (String, Vec<String>, Vec<String>) {
    let r = crate::support::fix_one(src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    let applied = r.applied.iter().map(|c| c.code.name().to_owned()).collect();
    let skipped = r
        .skipped
        .iter()
        .map(|s| s.change.code.name().to_owned())
        .collect();
    (after, applied, skipped)
}

/// A proc whose only call is a band's value is not made a task: the call
/// stands in no body, where no `await` can, so the fix is withheld at the
/// source, as for a call in a cut body or a finally (leaf 5YLKjc). Nothing
/// is tried, so nothing is skipped; before, the conversion was attempted
/// and `ldh fix`'s own check refused it (D-CHECKER-GAP in the fixed
/// program).
#[test]
fn a_proc_called_only_from_a_band_is_not_fixed() {
    let src = format!(
        "{FONT}proc show() -> u8 {{\n  text \"a\" at (0, 0) font talk\n  return 1\n}}\nraster road scroll.x {{\n  lines 0..16: show()\n}}\nscene S {{\n  loop {{ yield }}\n}}\n"
    );
    let (after, applied, skipped) = fixed(&src);
    assert!(applied.is_empty(), "applied: {applied:?}");
    assert_eq!(after, src, "the source changed");
    assert!(skipped.is_empty(), "skipped: {skipped:?}");
}

/// D-PROC-WAITS's fix is withheld where the proc's only call stands in a
/// cut body: the `await` there is D-CUT-BODY-WAITS (08 Revision 1375).
#[test]
fn a_proc_called_only_from_a_cut_body_is_not_fixed() {
    let src = format!(
        "{FONT}var m: u8 = 0\nproc hurt() {{\n  wait 3\n}}\nscene S {{\n  cut {{\n    hurt()\n  }}\n  loop {{ yield }}\n}}\n"
    );
    let (after, applied, _skipped) = fixed(&src);
    assert!(applied.is_empty(), "applied: {applied:?}");
    assert_eq!(after, src, "the source changed");
}

/// The same in a `finally`: the `await` there is D-FINALLY-EFFECT.
#[test]
fn a_proc_called_only_from_a_finally_is_not_fixed() {
    let src = format!(
        "{FONT}proc hurt() {{\n  wait 3\n}}\nscene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    hurt()\n  }}\n}}\n"
    );
    let (after, applied, _skipped) = fixed(&src);
    assert!(applied.is_empty(), "applied: {applied:?}");
    assert_eq!(after, src, "the source changed");
}

/// The guard is no blanket: a proc whose call is a statement of a script is
/// still fixed, and the fixed game checks clean.
#[test]
fn a_proc_whose_call_is_a_statement_is_still_fixed_clean() {
    let src = format!(
        "{FONT}proc hurt() {{\n  wait 3\n}}\nscene Play {{\n  hurt()\n  loop {{ yield }}\n}}\n"
    );
    let fixed = crate::support::fixed_clean(ldh_diag::Code::ProcWaits, &src);
    assert_eq!(
        fixed,
        src.replace("proc hurt", "task hurt")
            .replace("  hurt()", "  await hurt()")
    );
    assert!(errors(&fixed).is_empty(), "{:?}", errors(&fixed));
}
