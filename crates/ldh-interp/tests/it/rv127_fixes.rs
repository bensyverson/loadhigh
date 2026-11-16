//! Fixes of review rv127 F1's siblings: a top-level template, evaluated by
//! `ldh check` on the constants-only model (model.rs ▸
//! Model::for_constants), names the places a run's store names, and its
//! other holes' faults are reported as a run's power-on stops on them.

use ldh_diag::Severity;

use crate::support::{check, input, not_run, parse_clean};

/// The checker's errors for `src`, by code name.
fn errors(src: &str) -> Vec<String> {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = check(&files);
    checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// `ldh check`'s constant pass over `src`, which the checker accepts.
fn faults(src: &str) -> Vec<String> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::constant_faults(&checked)
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

/// A run of `src` for `ticks` ticks: its length, or its stop.
fn run(src: &str, ticks: u32) -> Result<usize, String> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::trace(&checked, &input(ticks, &[]))
        .map(|r| r.len())
        .map_err(|e| e.to_string())
}

/// Two scenes (`Q` sorts first), `decls` before them, `S` showing `T`.
fn program(decls: &str) -> String {
    format!(
        "fn zero() -> u8 {{\n  return 0\n}}\n{decls}scene S {{\n  level: u8 = 1\n  text T at (0, 0)\n  loop {{ yield }}\n}}\nscene Q {{\n  level: u8 = 2\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The first scene's field: its position was looked up in the blank
/// scene that stood at index 0 (a panic, "the len is 0").
#[test]
fn rv127_fix_a_template_naming_the_first_scenes_field_checks_clean() {
    let src = program("let U: text = \"L {Q.level}\"\nlet T: text = \"x\"\n");
    assert_eq!(errors(&src), Vec::<String>::new());
    assert_eq!(faults(&src), Vec::<String>::new());
    assert_eq!(run(&src, 2), Ok(2));
}

/// A constant that copies a kept single actor's field through a `fn`'s
/// local is D-LET-NOT-CONSTANT (leaf `NtXRvA`), so the checker refuses it
/// and `ldh check` evaluates no constant: the fault is reported once.
#[test]
fn rv127_fix_a_constant_copying_a_single_actors_field_through_a_local_is_refused() {
    for hole in ["P.hp", "P"] {
        let src = program(&format!(
            "actor P 8x8 {{\n  hp: u8 = 3\n  loop {{ yield }}\n}}\nlet V: text = \"P {{{hole}}}\"\nfn f() -> text {{\n  let s: text = V\n  return \"{{s}}\"\n}}\nlet T: text = f()\n"
        ));
        assert_eq!(
            errors(&src),
            [
                "D-LET-NOT-CONSTANT let T is evaluated at compile time, so it cannot read actor slots (f())"
            ],
            "{hole}"
        );
    }
}

/// A constant that passes such a template to a `fn` that shows its
/// parameter in a hole reads the field at compile time, before any actor
/// is live (the constants-only model had no groups: a panic at place.rs ▸
/// single). The checker now refuses it as D-LET-NOT-CONSTANT (leaf
/// `IztAHQ`), and every shape of a constant that reads a single actor's
/// field at compile time with it, so `ldh check` evaluates no such
/// constant and the interpreter does not run it. A `var`'s initializer
/// of the same shape, which no rule refuses, reads the field at power-on:
/// the run stops there.
#[test]
fn rv127_fix_a_constant_copying_a_single_actors_field_faults_as_the_run_stops() {
    let dead = "a field read or written through an actor that is no longer live";
    for hole in ["P.hp", "P"] {
        let decls = |word: &str| {
            program(&format!(
                "actor P 8x8 {{\n  hp: u8 = 3\n  loop {{ yield }}\n}}\nlet V: text = \"P {{{hole}}}\"\nfn f(s: text) -> text {{\n  return \"{{s}}\"\n}}\n{word} T: text = f(V)\n"
            ))
        };
        let src = decls("let");
        assert_eq!(
            errors(&src),
            [
                "D-LET-NOT-CONSTANT let T is evaluated at compile time, so it cannot read actor slots (V)"
            ],
            "{hole}"
        );
        not_run(&parse_clean("t.ldh", &src), "D-LET-NOT-CONSTANT");
        let src = decls("var");
        assert_eq!(errors(&src), Vec::<String>::new(), "{hole}");
        let r = run(&src, 2);
        assert!(r.as_ref().is_err_and(|e| e.contains(dead)), "{hole}: {r:?}");
    }
}

/// A `var` hole is kept as the `var`'s place, as a run keeps it, not
/// evaluated as a constant (the interpreter's gap, which hid a later
/// fault in a constant that reads the text). `K` reads the text as an
/// argument: a `fn` that reads it in its body reads its holes, and is
/// D-LET-NOT-CONSTANT (leaf `NtXRvA`).
#[test]
fn rv127_fix_a_var_hole_is_kept_so_a_later_fault_is_reported() {
    let src = program(
        "var hp: u8 = 3\nlet T: text = \"HP {hp}\"\nfn f(s: text) -> u8 {\n  return 10 / zero()\n}\nlet K: u8 = f(T)\n",
    );
    assert_eq!(errors(&src), Vec::<String>::new());
    assert_eq!(faults(&src), ["let K cannot be computed: division by zero"]);
    let r = run(&src, 2);
    assert!(
        r.as_ref().is_err_and(|e| e.contains("division by zero")),
        "{r:?}"
    );
}
