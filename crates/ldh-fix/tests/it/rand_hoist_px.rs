//! D-PROC-IN-EXPRESSION's hoist of a `rand` where its other operand or
//! its place is a `px` (review rv272 F3). `rand` draws a plain integer, so
//! the hoisted `let r: u8 = rand(..)` meets the `px`: where the hoist's
//! own result would be a new D-MIXED-TYPES, `ldh fix` withholds it
//! ("would introduce"), and every refusal in the chain names the move
//! that mends the type (`r as px`), so no step leaves the writer to work
//! it out.

use ldh_diag::{Code, Diagnostic};

use crate::support::{after, fix_one};

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "a.ldh".to_owned(),
        text: src.to_owned(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn remedy(src: &str, code: Code) -> String {
    let diags = diagnostics(src);
    let d = diags
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("no {}: {diags:#?}", code.name()));
    d.remedy.clone().expect("a remedy")
}

const COMPARE: &str = "game G { target: dmg, edition: 1 }
var x: px = 0
scene S {
  if rand(1, 6) > x { x = 1 }
  loop { yield }
}
start S
";

#[test]
fn a_rand_beside_a_px_is_refused_with_the_move_that_mends_its_type() {
    let r = remedy(COMPARE, Code::TypeMismatch);
    assert!(r.contains("then write r as px"), "{r}");
}

#[test]
fn the_hoist_that_would_leave_a_mixed_comparison_is_withheld() {
    let r = fix_one(COMPARE, &ldh_fix::FixOptions::default());
    assert_eq!(after(&r, "a.ldh"), COMPARE);
    assert!(
        r.skipped
            .iter()
            .any(|s| s.change.code == Code::ProcInExpression
                && s.why == ldh_fix::Skip::WouldIntroduce(vec![Code::MixedTypes])),
        "{:?}",
        r.skipped
    );
}

#[test]
fn the_hoisted_local_beside_a_px_names_its_conversion_and_the_fix_makes_it() {
    let hoisted = "game G { target: dmg, edition: 1 }
var x: px = 0
scene S {
  let r: u8 = rand(1, 6)
  if r > x { x = 1 }
  loop { yield }
}
start S
";
    let r = remedy(hoisted, Code::MixedTypes);
    assert_eq!(r, "write (r as px) > x");
    let fixed = fix_one(hoisted, &ldh_fix::FixOptions::default());
    assert!(
        after(&fixed, "a.ldh").contains("if (r as px) > x"),
        "{}",
        after(&fixed, "a.ldh")
    );
}

#[test]
fn a_rand_into_a_px_parameter_hoists_and_the_local_names_its_conversion() {
    let src = "game G { target: dmg, edition: 1 }
proc setp(v: px) { }
scene S {
  setp(rand(1, 5))
  loop { yield }
}
start S
";
    let r = fix_one(src, &ldh_fix::FixOptions::default());
    let fixed = after(&r, "a.ldh");
    assert!(
        fixed.contains("let r: u8 = rand(1, 5)\n  setp(r)"),
        "{fixed}"
    );
    let left = remedy(fixed, Code::TypeMismatch);
    assert!(left.starts_with("write r as px"), "{left}");
}
