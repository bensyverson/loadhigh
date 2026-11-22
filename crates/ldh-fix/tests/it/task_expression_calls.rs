//! D-TASK-NEVER-WAITS withholds its `task` → `proc` conversion where a
//! call a body holds stands where a proc cannot (leaf `yBwCvW`, 08
//! Revision 1440): inside an expression, or in a default other than as a
//! field's whole default. The conversion was offered there and `ldh fix`
//! refused it with D-PROC-IN-EXPRESSION, as D-FN-IMPURE's never was. The
//! remedy names the move, and with the move made the conversion applies.

use ldh_diag::{Code, Diagnostic};

use crate::support::{fix_one, fixed_clean};

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntask t() -> u8 {\n  return 3\n}\n";

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "a.ldh".to_owned(),
        text: src.to_owned(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

/// The one D-TASK-NEVER-WAITS of `rest` after the task, asserting that it
/// offers no conversion, that its message says why with `clause`, that its
/// remedy names the move with `remedy`, and that `ldh fix` attempts
/// nothing.
fn withheld(rest: &str, clause: &str, remedy: &str) {
    let src = format!("{HEAD}{rest}");
    let diags = diagnostics(&src);
    let theirs: Vec<&Diagnostic> = diags
        .iter()
        .filter(|d| d.code == Code::TaskNeverWaits)
        .collect();
    assert_eq!(theirs.len(), 1, "{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "a conversion is offered: {d:#?}");
    assert!(
        d.message.contains(clause),
        "the message does not say why: {}",
        d.message
    );
    let r = d.remedy.as_deref().unwrap_or("");
    assert!(r.contains(remedy), "the remedy does not name the move: {r}");
    let report = fix_one(&src, &ldh_fix::FixOptions::default());
    assert!(report.applied.is_empty(), "{:?}", report.applied);
    assert!(
        report.skipped.is_empty(),
        "a conversion was attempted: {:?}",
        report.skipped
    );
}

const STATEMENT: &str = "move the call to a statement of its own, then declare it proc";

#[test]
fn a_task_called_inside_a_scripts_expression_offers_no_conversion() {
    withheld(
        "scene S {\n  let x = t() + 1\n  wait 1\n}\nstart S\n",
        "; not fixable: t() is called inside an expression at :6",
        STATEMENT,
    );
    // The move made, the conversion applies and the game checks clean.
    fixed_clean(
        Code::TaskNeverWaits,
        &format!("{HEAD}scene S {{\n  let v = await t()\n  let x = v + 1\n  wait 1\n}}\nstart S\n"),
    );
}

#[test]
fn a_task_called_in_a_condition_offers_no_conversion() {
    withheld(
        "scene S {\n  if t() == 3 {\n    wait 1\n  }\n  wait 1\n}\nstart S\n",
        "inside an expression at :6",
        STATEMENT,
    );
    withheld(
        "var go: u8 = 0\nscene S {\n  every frame when t() == 3 {\n    go = 1\n  }\n  wait 1\n}\nstart S\n",
        "inside an expression at :7",
        STATEMENT,
    );
}

/// A parameter's default is an argument of every call that leaves it out,
/// where a proc is refused even as the whole default (decl_calls.rs).
#[test]
fn a_task_called_in_a_parameters_default_offers_no_conversion() {
    withheld(
        "var got: u8 = 0\nproc p(x: u8 = t()) {\n  got = x\n}\n\
         scene S {\n  p()\n  wait 1\n}\nstart S\n",
        "; not fixable: t() is called in the default of parameter x of proc p",
        "move the call out of the default, then declare it proc",
    );
    fixed_clean(
        Code::TaskNeverWaits,
        &format!(
            "{HEAD}var got: u8 = 0\nproc p(x: u8) {{\n  got = x\n}}\n\
             scene S {{\n  let v = await t()\n  p(v)\n  wait 1\n}}\nstart S\n"
        ),
    );
}

#[test]
fn a_task_called_inside_a_field_defaults_expression_offers_no_conversion() {
    withheld(
        "actor A 8x8 {\n  hp: u8 = t() + 1\n  wait 1\n}\n\
         scene S {\n  spawn A()\n  wait 1\n}\nstart S\n",
        "; not fixable: t() is called in the default of A.hp",
        "move the call out of the default, then declare it proc",
    );
}

/// What must still convert: a field default's whole value may be a proc's
/// call (question 413), and so may a match arm's whole expression.
#[test]
fn a_task_called_where_a_proc_may_stand_keeps_its_conversion() {
    for rest in [
        "actor A 8x8 {\n  hp: u8 = t()\n  wait 1\n}\nscene S {\n  spawn A()\n  wait 1\n}\nstart S\n",
        "record R {\n  a: u8 = t()\n}\nscene S {\n  let r = R()\n  wait 1\n}\nstart S\n",
        "var n: u8 = 0\nscene S {\n  match n {\n    _ => t()\n  }\n  wait 1\n}\nstart S\n",
        "scene S {\n  let x = await t()\n  wait 1\n}\nstart S\n",
    ] {
        fixed_clean(Code::TaskNeverWaits, &format!("{HEAD}{rest}"));
    }
}
