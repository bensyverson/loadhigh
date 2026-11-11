//! A proc call inside a template hole is D-PROC-IN-EXPRESSION (03 ▸
//! Templates; 03 ▸ Where a proc may be called; ruled by Ben 2026-11-10):
//! reported at the call's place inside the string, without a fix.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics.clone()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

const TWICE: &str = "var n: u8 = 0\nproc twice(x: u8) -> u8 {\n  n = x\n  return x\n}\n";

#[test]
fn a_proc_in_a_hole_of_text_at_is_refused_at_the_call() {
    let src = format!("{TWICE}proc show() {{\n  text \"hp {{twice(3)}}\" at (0, 0)\n}}\n");
    let got = names(&src);
    // Line 7: `  text "hp {twice(3)}"`; the call starts at column 13.
    assert!(
        got.len() == 1
            && got[0].starts_with("D-PROC-IN-EXPRESSION :7:13 twice(3) is a proc call inside the expression {twice(3)}"),
        "got {got:#?}"
    );
    let ds = diags(&src);
    assert!(ds[0].fixes.is_empty(), "want no fix, got {:?}", ds[0].fixes);
    let remedy = ds[0].remedy.as_deref().unwrap_or("");
    assert!(
        remedy.starts_with("let t = twice(3) on the line before; a proc is"),
        "got {remedy:?}"
    );
}

#[test]
fn a_proc_in_a_hole_of_a_stored_template_is_refused() {
    let src = format!(
        "{TWICE}proc show() {{\n  let msg = \"hp {{twice(3)}}\"\n  text msg at (0, 0)\n}}\n"
    );
    let got = names(&src);
    assert!(
        got.len() == 1 && got[0].starts_with("D-PROC-IN-EXPRESSION :7:"),
        "got {got:#?}"
    );
}

#[test]
fn rand_in_a_hole_is_refused() {
    let got = names("proc show() {\n  text \"{rand(0, 300)}\" at (0, 0)\n}\n");
    assert!(
        got.len() == 1
            && got[0].starts_with("D-PROC-IN-EXPRESSION :2:10 rand(0, 300) is a proc call"),
        "got {got:#?}"
    );
}

#[test]
fn a_proc_and_rand_nested_in_a_hole_are_each_refused() {
    let src = format!("{TWICE}proc show() {{\n  text \"{{twice(rand(0, 3))}}\" at (0, 0)\n}}\n");
    let got = names(&src);
    assert!(
        got.len() == 2
            && got
                .iter()
                .all(|d| d.starts_with("D-PROC-IN-EXPRESSION :7:")),
        "got {got:#?}"
    );
}

#[test]
fn a_fn_call_and_arithmetic_in_a_hole_shown_at_once_are_clean() {
    clean(
        "var hp: u8 = 3\nfn dbl(x: u8) -> u8 {\n  return x * 2\n}\nproc show() {\n  text \"{dbl(hp)} {hp + 1}\" at (0, 0)\n}\n",
    );
}

#[test]
fn variable_field_and_table_cell_holes_are_clean() {
    clean(
        "record S { x: u8 }\nvar s: S = S(x: 0)\nvar hp: u8 = 3\nlet NAMES: u8[2] = [4, 5]\nproc show() {\n  text \"{hp} {s.x} {NAMES[1]}\" at (0, 0)\n}\n",
    );
}

/// A top-level `let` of a template is a stored template, whose holes are
/// read where it is shown (03 ▸ Templates; question 154): D-LET-NOT-CONSTANT
/// does not look inside them, so a `var`, a field or a button in a hole is
/// clean, and a proc in one is D-PROC-IN-EXPRESSION alone.
#[test]
fn a_top_level_let_of_a_template_may_hold_run_time_state_in_its_holes() {
    clean(
        "record S { x: u8 }\nvar s: S = S(x: 0)\nvar hp: u8 = 3\nlet T: text = \"hp {hp} {s.x} {ticks}\"\nproc show() {\n  text T at (0, 0)\n}\n",
    );
}

#[test]
fn a_proc_in_a_hole_of_a_top_level_let_is_refused_once() {
    let src = "let L = \"{rand(0, 3)}\"\nproc show() {\n  text L at (0, 0)\n}\n";
    let got = names(src);
    assert!(
        got.len() == 1 && got[0].starts_with("D-PROC-IN-EXPRESSION :1:"),
        "got {got:#?}"
    );
    // No line before a top-level `let` can hold the call: a `let` there is
    // evaluated at compile time too.
    let d = &diags(src)[0];
    assert_eq!(
        d.remedy.as_deref(),
        Some("call it in a proc, keep its result in a var, and name the var in the hole")
    );
    assert!(d.fixes.is_empty());
    let src = format!("{TWICE}let M: text = \"hp {{twice(3)}}\"\n");
    let got = names(&src);
    assert!(
        got.len() == 1 && got[0].starts_with("D-PROC-IN-EXPRESSION :6:"),
        "got {got:#?}"
    );
}

/// A task in a hole of a top-level `let` stays D-LET-NOT-CONSTANT, as it
/// was before holes were skipped (question 156).
#[test]
fn a_task_in_a_hole_of_a_top_level_let_is_still_let_not_constant() {
    let got = names("task t() -> u8 {\n  wait 1\n  return 1\n}\nlet T = \"{t()}\"\n");
    assert!(
        got.len() == 1
            && got[0].starts_with("D-LET-NOT-CONSTANT :5:")
            && got[0].contains("cannot read task t (t())"),
        "got {got:#?}"
    );
}

/// Outside a hole the `let` is still held to compile-time values.
#[test]
fn a_top_level_let_beside_a_template_still_reads_no_var() {
    let got = names("var hp: u8 = 3\nlet N: u8 = hp\n");
    assert!(
        got.len() == 1 && got[0].starts_with("D-LET-NOT-CONSTANT :2:"),
        "got {got:#?}"
    );
}
