//! The pattern rules moved from the walk over the CST into the elaborator
//! (question 428 (c), leaf `n3OK3g`; pattern_rules.rs): each position the
//! elaborator now reports them from, and what the move makes newly
//! reachable there (a statement after a refused one, an item declared
//! twice, an Unknown scrutinee, a report doubled by the two passes).

use ldh_diag::Diagnostic;

const DECLS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n\
                     enum Mood { calm, angry }\nenum Dir2 { up, down }\nrecord Rr { x: u8 }\n";

fn check(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn codes(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn count(ds: &[Diagnostic], code: &str) -> usize {
    ds.iter().filter(|d| d.code.name() == code).count()
}

/// A match after a refused statement of its block is still judged: the
/// elaborator goes on past the refusal, as the walk did.
#[test]
fn a_match_after_a_refused_statement_is_still_judged() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  let x: u8 = true\n  match m {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
    );
    let ds = check(&src);
    assert_eq!(count(&ds, "D-MATCH-NOT-EXHAUSTIVE"), 1, "{:?}", codes(&ds));
    assert_eq!(count(&ds, "D-TYPE-MISMATCH"), 1, "{:?}", codes(&ds));
}

/// A match nested in the arm of a match whose scrutinee is Unknown is
/// judged; the outer one, poison, is not.
#[test]
fn a_match_in_an_arm_of_an_unknown_scrutinee_is_judged() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  match nosuch {{\n    .calm => {{\n      match m {{\n        .angry => {{ return 1 }}\n      }}\n    }}\n  }}\n  return 0\n}}\n"
    );
    let ds = check(&src);
    let missing: Vec<_> = ds
        .iter()
        .filter(|d| d.code.name() == "D-MATCH-NOT-EXHAUSTIVE")
        .map(|d| d.message.clone())
        .collect();
    assert_eq!(missing, ["match on Mood misses calm"], "{:?}", codes(&ds));
    assert!(count(&ds, "D-UNKNOWN-NAME") >= 1, "{:?}", codes(&ds));
}

/// A second callable of the same name is D-MEMBER-TWICE, and its body is not
/// judged again: one non-exhaustive match is reported, the first's.
#[test]
fn a_callable_declared_twice_is_judged_once() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  match m {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\nfn g(m: Mood) -> u8 {{\n  match m {{\n    .angry => {{ return 1 }}\n  }}\n  return 0\n}}\n"
    );
    let ds = check(&src);
    assert_eq!(count(&ds, "D-MATCH-NOT-EXHAUSTIVE"), 1, "{:?}", codes(&ds));
}

/// A payload variant written bare in a `let … else` is reported once,
/// worded for a `let`.
#[test]
fn a_let_else_pattern_missing_its_payload_is_reported_once() {
    let src = format!(
        "{DECLS}fn g(a: Action) -> u8 {{\n  let Action.Heal = a else {{ return 0 }}\n  return 1\n}}\n"
    );
    let ds = check(&src);
    assert_eq!(
        count(&ds, "D-PATTERN-MISSING-PAYLOAD"),
        1,
        "{:?}",
        codes(&ds)
    );
}

/// An `if let` and a `guard let` pattern qualified by another enum: the
/// mismatch names the clause's form.
#[test]
fn a_clause_pattern_of_another_enum_names_its_form() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  if let Dir2.up = m {{ return 1 }}\n  guard let Dir2.down = m else {{ return 2 }}\n  return 0\n}}\n"
    );
    let ds = check(&src);
    let mismatch: Vec<_> = ds
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-MISMATCH")
        .map(|d| d.message.clone())
        .collect();
    assert!(
        mismatch.iter().any(|m| m.contains("an if let pattern")),
        "{mismatch:?}"
    );
    assert!(
        mismatch.iter().any(|m| m.contains("a guard let pattern")),
        "{mismatch:?}"
    );
}

/// A keyword where a destructuring `let`'s binder could stand is
/// D-RESERVED-NAME.
#[test]
fn a_keyword_in_a_destructuring_let_is_a_reserved_name() {
    let src = format!("{DECLS}fn g() -> u8 {{\n  let (true, x) = (1, 2)\n  return x\n}}\n");
    let ds = check(&src);
    assert_eq!(count(&ds, "D-RESERVED-NAME"), 1, "{:?}", codes(&ds));
}

/// A qualifier that names nothing is reported beside an error elsewhere
/// in the program, as the walk's was: one fault, one error, but two faults
/// two.
#[test]
fn an_undeclared_qualifier_is_reported_beside_another_error() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  let x: u8 = true\n  match m {{\n    Mod.calm => {{ return 1 }}\n    _ => {{ return 2 }}\n  }}\n}}\n"
    );
    let ds = check(&src);
    assert!(
        ds.iter()
            .any(|d| d.code.name() == "D-UNKNOWN-NAME" && d.message.starts_with("Mod ")),
        "{:?}",
        codes(&ds)
    );
    assert_eq!(count(&ds, "D-TYPE-MISMATCH"), 1, "{:?}", codes(&ds));
}

/// A record named as a pattern's qualifier names nothing an enum is:
/// D-UNKNOWN-NAME for the whole path, beside another error.
#[test]
fn a_record_qualifier_is_reported_beside_another_error() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  let x: u8 = true\n  match m {{\n    Rr.calm => {{ return 1 }}\n    _ => {{ return 2 }}\n  }}\n}}\n"
    );
    let ds = check(&src);
    assert!(
        ds.iter()
            .any(|d| d.code.name() == "D-UNKNOWN-NAME" && d.message.starts_with("Rr.calm")),
        "{:?}",
        codes(&ds)
    );
}
