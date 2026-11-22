//! Review rv240's probes of `ldh fix` on 9acc93f2.

use ldh_check::{CheckOptions, SourceFile};
use ldh_fix::FixOptions;

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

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

const SCENE_DEFAULT: &str = "proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
                             scene S {\n  x: u8 = pick()\n  loop { yield }\n}\nstart S\n";

/// `ldh fix` makes no change: the remedy the diagnostic prints is the edit
/// the fix's own re-check refuses (the conversion would introduce
/// D-CHECKER-GAP, the `await` having failed to parse).
#[test]
fn a_proc_called_only_from_a_scene_field_default_is_not_fixed() {
    let src = format!("{FONT}palette p (white, lightgray, darkgray, black)\n{SCENE_DEFAULT}");
    let r = crate::support::fix_one(&src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    assert_eq!(after, src, "the source changed");
    assert!(r.applied.is_empty(), "applied: {:?}", r.applied);
    assert!(
        r.skipped.iter().any(|s| {
            s.change.code == ldh_diag::Code::ProcWaits
                && format!("{:?}", s.why).contains("CheckerGap")
        }),
        "skipped: {:?}",
        r.skipped
            .iter()
            .map(|s| format!("{:?}", s.why))
            .collect::<Vec<_>>()
    );
}

/// The edit the remedy names — `task pick` and `await pick()` in the field
/// default — is what the author is told to write, and it is no program.
#[test]
#[ignore = "rv240 F1: the task conversion a scene field default's remedy names leaves a program the checker refuses"]
fn f1_the_task_conversion_a_scene_field_defaults_remedy_names_checks_clean() {
    let fixed = format!(
        "{FONT}palette p (white, lightgray, darkgray, black)\n\
         task pick() -> u8 {{\n  wait 3\n  return 0\n}}\n\
         scene S {{\n  x: u8 = await pick()\n  loop {{ yield }}\n}}\nstart S\n"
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
