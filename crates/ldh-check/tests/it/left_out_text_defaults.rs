//! A body that calls a `fn` leaving out a text default reads that
//! default's holes, whether or not anything shows the result (rulings ▸
//! Ninety-sixth round 5, question 726 (a); template_walk.rs ▸
//! Walker::passed): the template can reach a hole the body shows through
//! a return or an `inout` fill, which the checker does not follow.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error's code and message.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn has(decls: &str, code: &str) {
    let e = errors(decls);
    assert!(
        e.iter().any(|m| m.starts_with(code)),
        "{code} missing: {e:?}"
    );
}

fn clean(decls: &str) {
    assert_eq!(errors(decls), Vec::<String>::new());
}

const LATER: &str = "var later: u8 = 3\n";

/// `k` returns its parameter whole; its default holds `"<{later}>"`.
const K: &str = "fn k(s: text = \"<{later}>\") -> text {\n  return s\n}\n";

/// The result never shown: still read (the conservative rule).
#[test]
fn a_left_out_default_whose_result_is_never_shown_is_read() {
    has(
        &format!(
            "{K}fn g() -> u8 {{\n  let t: text = k()\n  return 1\n}}\nvar W: u8 = g()\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// Given an argument, the default is not left out: clean.
#[test]
fn a_default_given_an_argument_is_not_read() {
    clean(&format!(
        "{K}fn g() -> text {{\n  let t: text = k(\"x\")\n  return \"{{t}}\"\n}}\nvar W: text = g()\n{LATER}"
    ));
}

/// With `later` started before the body runs: clean.
#[test]
fn a_left_out_default_read_after_its_var_starts_is_clean() {
    clean(&format!(
        "{LATER}{K}fn g() -> text {{\n  let t: text = k()\n  return \"{{t}}\"\n}}\nvar W: text = g()\n"
    ));
}

/// A default that is not text (`u8`) has no holes to read: its run is
/// what counts, and it reads nothing late here.
#[test]
fn a_left_out_number_default_has_no_holes() {
    clean(&format!(
        "fn n(x: u8 = 3) -> u8 {{\n  return x\n}}\nfn g() -> u8 {{\n  return n()\n}}\nvar W: u8 = g()\n{LATER}"
    ));
}

/// D-LET-NOT-CONSTANT: a `let`'s start runs `g`, which leaves out a
/// default whose hole names a `let` holding a template that reads a
/// `var`. (A default's hole naming the `var` itself is caught by `k`'s
/// effect facts already.)
#[test]
fn a_left_out_default_reaching_a_var_is_not_constant() {
    has(
        "var hp: u8 = 3\nlet V: text = \"{hp}\"\nfn k(s: text = \"<{V}>\") -> text {\n  return s\n}\nfn g() -> text {\n  let t: text = k()\n  return \"{t}\"\n}\nlet W: text = g()\n",
        "D-LET-NOT-CONSTANT",
    );
}

/// D-SCENE-NOT-CURRENT: a top-level initializer runs `g` at power-on,
/// which leaves out a default naming a scene's field.
#[test]
fn a_left_out_default_naming_a_scene_field_at_power_on_is_not_current() {
    has(
        "fn k(s: text = \"<{S.level}>\") -> text {\n  return s\n}\nfn g() -> text {\n  let t: text = k()\n  return \"{t}\"\n}\nvar W: text = g()\n",
        "D-SCENE-NOT-CURRENT",
    );
}

/// D-SCENE-NOT-CURRENT: another scene's body leaves out the default.
#[test]
fn a_left_out_default_naming_a_scene_field_in_another_scene_is_not_current() {
    has(
        "fn k(s: text = \"<{S.level}>\") -> text {\n  return s\n}\nscene T {\n  let t: text = k()\n  let u: text = \"{t}\"\n  loop { yield }\n}\n",
        "D-SCENE-NOT-CURRENT",
    );
}

/// An initializer that stores `k()`'s result stores the default's
/// template again, so nothing is read at its start: clean while nothing
/// shows it.
#[test]
fn an_initializer_storing_a_left_out_default_reads_no_hole() {
    clean(&format!("{K}var W: text = k()\n{LATER}"));
}

/// But the `var` holds the template from then on: a later initializer
/// that shows it reads the default's holes (found by fix136).
#[test]
fn a_stored_left_out_default_shown_by_a_later_initializer_is_read() {
    has(
        &format!(
            "{K}var W: text = k()\nfn sh(t: text) -> text {{\n  return \"{{t}}\"\n}}\nvar B: text = sh(W)\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// A call statement leaves out its defaults as a call expression does:
/// what the default runs is read where the statement runs, at a top-level
/// initializer's start through `g`.
#[test]
fn a_call_statement_runs_a_left_out_default() {
    has(
        &format!(
            "fn f(inout o: u8, n: u8 = later) {{\n  o = n\n}}\nfn g() -> u8 {{\n  var x: u8 = 0\n  f(&x)\n  return x\n}}\nvar W: u8 = g()\n{LATER}"
        ),
        "D-VAR-NOT-STARTED",
    );
}

/// The same in another scene's body: a proc's default naming a scene's
/// field runs where that scene is current, not the field's.
#[test]
fn a_call_statement_in_another_scene_runs_a_default_naming_a_field() {
    has(
        "proc p(n: u8 = S.level) {\n  var k: u8 = n\n}\nscene T {\n  p()\n  loop { yield }\n}\n",
        "D-SCENE-NOT-CURRENT",
    );
}
