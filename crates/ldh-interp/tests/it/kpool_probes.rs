//! Leaf `PwShkY`'s interpreter probes: what a kind with two pools does
//! with a spawn naming no pool, and whether a `proc`'s or `task`'s left-out
//! text default escapes D-SCENE-NOT-CURRENT or D-VAR-NOT-STARTED.

use ldh_diag::Severity;
use ldh_ir::TraceRecord;

use crate::support::{check, input, parse_clean, run};

/// The checker's errors for `src`, and, when it accepts it, what `ticks`
/// ticks give.
fn verdict(src: &str, ticks: u32) -> String {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    assert!(files[0].errors().is_empty(), "{:?}", files[0].errors());
    let checked = check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return format!("refused: {errors:?}");
    }
    match ldh_interp::trace(&checked, &input(ticks, &[])) {
        Ok(_) => "accepted, runs".into(),
        Err(e) => format!("accepted, FAULTS: {e:?}"),
    }
}

fn var(r: &[TraceRecord], name: &str) -> i64 {
    r.last().expect("a record").vars[name]
}

/// A spawn naming no pool fills the kind's single slot even where the
/// kind has two pools of 4, whichever is declared last: the second such
/// spawn fails, so the checker's "spawn of K can fail" names what fails
/// (crates/ldh-check/tests/it/kind_pools.rs).
#[test]
fn a_spawn_naming_no_pool_of_a_two_pool_kind_fills_the_single_slot() {
    for order in [["ks", "ls"], ["ls", "ks"]] {
        let src = format!(
            "var g: u8 = 0\nactor K 8x8 {{\n  loop {{ yield }}\n}}\npool {}: K[4]\npool {}: K[4]\nscene S {{\n  spawn K() else {{ g = 1 }}\n  spawn K() else {{ g = 2 }}\n  loop {{ yield }}\n}}\nstart S\n",
            order[0], order[1]
        );
        let r = run(&parse_clean("t.ldh", &src), &input(2, &[])).expect("the run");
        assert_eq!(var(&r, "g"), 2, "{src}");
    }
}

/// Title shows the left-out default of `show`, whose hole names Level's
/// field, while Level is not current.
const SCENES: &str = "scene Level {\n  score: u8 = 0\n  loop { yield }\n}\nscene Title {\n  messages rows 4 at row 14\n  CALL\n  wait 1\n  goto Level\n}\nstart Title\n";

fn scenes(decl: &str, call: &str) -> String {
    format!("{}{decl}", SCENES.replace("CALL", call))
}

/// The control: the same template passed as an argument is refused.
#[test]
fn a_tasks_shown_argument_naming_another_scenes_field_is_refused() {
    let v = verdict(
        &scenes(
            "task show(s: text) {\n  await say s speed max\n}\n",
            "await show(\"S {Level.score}\")",
        ),
        4,
    );
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// Question 726 (a)'s rule reads a `fn`'s left-out text default only
/// (template_walk.rs ▸ Walker::text_default); a `task`'s, shown by `say`
/// while Title is current, names Level's field.
#[test]
#[ignore = "backlog: kpool (rulings ▸ Ninety-seventh round 2)"]
fn a_tasks_left_out_text_default_naming_another_scenes_field_is_refused() {
    let v = verdict(
        &scenes(
            "task show(s: text = \"S {Level.score}\") {\n  await say s speed max\n}\n",
            "await show()",
        ),
        4,
    );
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// The control: the same template passed to a `proc` is refused.
#[test]
fn a_procs_shown_argument_naming_another_scenes_field_is_refused() {
    let v = verdict(
        &scenes(
            "proc show(s: text) {\n  text s at (0, 1)\n}\n",
            "show(\"S {Level.score}\")",
        ),
        4,
    );
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// A `proc`'s left-out text default, drawn by `text … at` while Title is
/// current, names Level's field.
#[test]
#[ignore = "backlog: kpool (rulings ▸ Ninety-seventh round 2)"]
fn a_procs_left_out_text_default_naming_another_scenes_field_is_refused() {
    let v = verdict(
        &scenes(
            "proc show(s: text = \"S {Level.score}\") {\n  text s at (0, 1)\n}\n",
            "show()",
        ),
        4,
    );
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// D-VAR-NOT-STARTED has no `proc` route: a `proc`'s left-out text
/// default returned whole by an initializer and shown by a later one
/// cannot run at power-on, since no initializer calls a `proc`
/// (D-PROC-IN-EXPRESSION).
#[test]
fn a_procs_left_out_text_default_cannot_reach_power_on() {
    let v = verdict(
        "scene S {\n  loop { yield }\n}\nstart S\nproc k(s: text = \"<{later}>\") -> text {\n  return s\n}\nvar W: text = k()\nfn sh(t: text) -> text {\n  return \"{t}\"\n}\nvar B: text = sh(W)\nvar later: u8 = 3\n",
        1,
    );
    assert!(
        v.starts_with("refused") && v.contains("D-PROC-IN-EXPRESSION"),
        "{v}"
    );
}
