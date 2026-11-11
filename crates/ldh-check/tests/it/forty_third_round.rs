//! Rulings ▸ Forty-third round 6 and 10 (questions 155 and 156, leaf
//! `va2Fvz`): a name both declared and brought in by `use m { x }` is
//! D-MEMBER-TWICE at the later of the two, and the qualified form stays
//! legal; a task called in a hole of a top-level `let` or `var` is
//! D-TASK-WITHOUT-AWAIT with a top-level remedy.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

// ---- question 155: declared and imported -------------------------------------

/// Each case: the `use` line, the declaration (one line), the module's
/// reach and the name.
const CASES: &[(&str, &str, &str, &str)] = &[
    (
        "use std.platformer { step }",
        "fn step(x: u8) -> u8 { return x }",
        "platformer",
        "step",
    ),
    (
        "use std.sound { fresh }",
        "var fresh: u8 = 0",
        "sound",
        "fresh",
    ),
    (
        "use std.platformer { State }",
        "record State { a: u8 }",
        "platformer",
        "State",
    ),
];

#[test]
fn a_declared_and_imported_name_is_refused_at_the_later_of_the_two() {
    for &(import, decl, reach, name) in CASES {
        for (first, second) in [(import, decl), (decl, import)] {
            let src = format!("{first}\n{second}\n");
            let got = all(&src);
            assert_eq!(got.len(), 1, "{src}\n{got:#?}");
            let d = &got[0];
            assert!(
                d.starts_with(&format!(
                    "D-MEMBER-TWICE: {name} is named twice in the program"
                )),
                "{d}"
            );
            assert!(d.ends_with(":2"), "the later line: {d}");
            assert!(
                d.contains(&format!("write it qualified, {reach}.{name}")),
                "the escape hatch: {d}"
            );
        }
    }
}

#[test]
fn a_qualified_use_beside_a_same_named_declaration_is_clean() {
    let src = "use std.sound\nvar fresh: u8 = 0\nproc p() {\n  fresh = sound.fresh\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
    let src = "use std.platformer\nrecord State { a: u8 }\nvar s: platformer.State = platformer.State()\nvar t: State = State(a: 1)\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// The bare name means the declaration in either order: the call is
/// checked against the program's `proc step(x: u8)`, never platformer's.
#[test]
fn the_bare_name_means_the_declaration_in_either_order() {
    let decl = "proc step(x: u8) {\n}\n";
    let import = "use std.platformer { step }\n";
    let body = "proc p() {\n  step(3)\n}\n";
    for src in [
        format!("{import}{decl}{body}"),
        format!("{decl}{import}{body}"),
    ] {
        let got = all(&src);
        assert_eq!(got.len(), 1, "{got:#?}");
        assert!(got[0].starts_with("D-MEMBER-TWICE"), "{got:#?}");
    }
}

// ---- question 156: a task in a hole of a top-level let or var ---------------

const TASK: &str = "task t() -> u8 {\n  wait 1\n  return 1\n}\n";

#[test]
fn a_task_in_a_hole_of_a_top_level_let_is_task_without_await() {
    for decl in ["let T: text = \"a {t()}\"", "var T: text = \"a {t()}\""] {
        let src = format!("{TASK}{decl}\n");
        let got = all(&src);
        assert_eq!(got.len(), 1, "{decl}: {got:#?}");
        let d = &got[0];
        assert!(
            d.starts_with(
                "D-TASK-WITHOUT-AWAIT: t is a task; calling it without await discards its waits"
            ),
            "{d}"
        );
        assert!(
            d.contains(
                "| call it in a task, keep its result in a var, and name the var in the hole"
            ),
            "{d}"
        );
        assert!(d.ends_with(":5"), "{d}");
    }
}

/// The run-time state the walk still refuses outside a hole draws its own
/// code beside it.
#[test]
fn a_task_outside_a_hole_of_a_top_level_let_is_still_let_not_constant() {
    let src = format!("{TASK}let T: u8 = t()\n");
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.starts_with("D-LET-NOT-CONSTANT")),
        "{got:#?}"
    );
    assert!(
        !got.iter().any(|d| d.starts_with("D-TASK-WITHOUT-AWAIT")),
        "{got:#?}"
    );
}
