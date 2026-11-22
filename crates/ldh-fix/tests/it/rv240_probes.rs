//! Review rv240's probes of `ldh fix` on 9acc93f2.

use ldh_check::{CheckOptions, SourceFile};
use ldh_fix::FixOptions;

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

/// Every diagnostic `text` gives, the target settling.
fn diagnostics(text: &str) -> Vec<ldh_diag::Diagnostic> {
    let sources = [SourceFile {
        name: "a.ldh".to_owned(),
        text: text.to_owned(),
    }];
    ldh_check::check_sources(&sources, &CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn errors(text: &str) -> Vec<String> {
    diagnostics(text)
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

const SCENE_DEFAULT: &str = "proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
                             scene S {\n  x: u8 = pick()\n  loop { yield }\n}\nstart S\n";

/// A scene's field default holds a call no body does, where no `await` can
/// stand: the task conversion is withheld before offering (review rv240
/// F1), so `ldh fix` has nothing to skip and the source is untouched.
#[test]
fn a_proc_called_only_from_a_scene_field_default_is_not_fixed() {
    let src = format!("{FONT}palette p (white, lightgray, darkgray, black)\n{SCENE_DEFAULT}");
    let offered: Vec<_> = diagnostics(&src)
        .into_iter()
        .filter(|d| d.code == ldh_diag::Code::ProcWaits)
        .collect();
    assert_eq!(offered.len(), 1, "{offered:#?}");
    assert!(
        offered[0].fixes.is_empty(),
        "a task conversion is offered at a place no await can stand: {:?}",
        offered[0].remedy
    );
    let r = crate::support::fix_one(&src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    assert_eq!(after, src, "the source changed");
    assert!(r.applied.is_empty(), "applied: {:?}", r.applied);
    assert!(r.skipped.is_empty(), "skipped: {:?}", r.skipped);
}

/// The move the remedy names — a constant default, then the call in the
/// scene's script where it can be awaited — checks clean. (The edit the old
/// remedy named, `task pick` and `await pick()` in the field default, is no
/// program: `f1_an_await_in_a_scene_field_default_does_not_parse`.)
#[test]
fn f1_the_move_a_scene_field_defaults_remedy_names_checks_clean() {
    let fixed = format!(
        "{FONT}palette p (white, lightgray, darkgray, black)\n\
         task pick() -> u8 {{\n  wait 3\n  return 0\n}}\n\
         scene S {{\n  x: u8 = 0\n  x = await pick()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(errors(&fixed).is_empty(), "{:?}", errors(&fixed));
}

/// The guard is no blanket: a proc whose only call stands in a scene's map
/// index is not fixed, and the source is untouched.
#[test]
fn a_proc_called_only_from_a_map_index_is_not_fixed() {
    let src = format!(
        "{FONT}palette p (white, lightgray, darkgray, black)\n\
         map level cell 8 ram legend {{\n  '.': empty\n}} \"\"\"\n{{.*4}}\n{{.*4}}\n{{.*4}}\n{{.*4}}\n\"\"\"\n\
         let LEVELS: map[1] = [level]\n\
         proc pick() -> u8 {{\n  wait 3\n  return 0\n}}\n\
         scene S {{\n  map LEVELS[pick()]\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = crate::support::fix_one(&src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    assert_eq!(after, src, "the source changed");
    assert!(r.applied.is_empty(), "applied: {:?}", r.applied);
}

/// A `fn`'s proc half may stand as a scene's field default whole value
/// (question 413), so `ldh fix` takes the fn → proc conversion there, and
/// the result checks clean when the text draws in a fixed font.
#[test]
fn a_fn_called_only_from_a_scene_field_default_takes_the_proc_half() {
    let src = format!(
        "{FONT}palette p (white, lightgray, darkgray, black)\n\
         fn label() -> u8 {{\n  text \"a\" at (0, 0) font talk\n  return 1\n}}\n\
         scene S {{\n  x: u8 = label()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = crate::support::fix_one(&src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    assert_ne!(after, src, "the proc half was withheld");
    assert!(after.contains("proc label()"), "{after}");
    let fixed = after.replace("at (0, 0) font talk", "at (0, 0) font big");
    assert!(errors(&fixed).is_empty(), "{:?}", errors(&fixed));
}
