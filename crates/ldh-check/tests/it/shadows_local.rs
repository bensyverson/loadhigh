//! D-SHADOWS-LOCAL (rulings ▸ Forty-first round 2, question 125): within
//! one callable or owner body, a local named like a local of an enclosing
//! scope or like a parameter is refused. Two locals of one name in sibling
//! scopes hide nothing and stay legal; two in one scope stay D-MEMBER-TWICE.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

#[test]
fn a_local_named_like_a_parameter_is_refused() {
    let src = "proc p(n: u8) {\n  let n: u8 = 1\n}\n";
    assert_eq!(
        all(src),
        vec![
            "D-SHADOWS-LOCAL: local n hides the parameter n | this local hides the parameter n; give it its own name, since a name means one thing in one body :2:7"
        ]
    );
}

#[test]
fn a_local_named_like_an_outer_local_is_refused_at_any_depth() {
    let src = "proc p(c: bool) {\n  let x: u8 = 1\n  if c {\n    if c {\n      let x: u8 = 2\n    }\n  }\n}\n";
    assert_eq!(
        all(src),
        vec![
            "D-SHADOWS-LOCAL: local x hides the outer local x | this local hides the outer local x; give it its own name, since a name means one thing in one body :5:11"
        ]
    );
}

#[test]
fn a_loop_variable_or_a_pattern_binder_hides_an_outer_local_too() {
    let src = "union Act { Idle, Move(by: i8) }\nproc p(a: Act) {\n  let i: u8 = 0\n  let by: i8 = 0\n  for i in 0..3 { }\n  match a {\n    .Move(by) => { }\n    .Idle => { }\n  }\n}\n";
    let got: Vec<String> = all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-SHADOWS-LOCAL"))
        .collect();
    assert_eq!(got.len(), 2, "{:#?}", all(src));
}

#[test]
fn locals_of_one_name_in_sibling_scopes_are_legal() {
    let src = "union Act { Idle, Move(by: i8) }\nproc p(c: bool, a: Act) {\n  if c {\n    let t: u8 = 1\n  } else {\n    let t: u8 = 2\n  }\n  for i in 0..3 { }\n  for i in 0..3 { }\n  match a {\n    .Move(by) => { let k: i8 = by }\n    .Idle => { let k: i8 = 0 }\n  }\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn two_handlers_and_the_script_of_one_owner_are_siblings() {
    let src = "game G { target: dmg, edition: 1 }\nsprite dot 8x8 (d)\nactor Coin 8x8 sprite dot {}\nactor Hero 8x8 sprite dot {\n  on hit Coin as c { kill c }\n  on press a { let c: u8 = 1 }\n  every frame { let c: u8 = 2 }\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// A nested local named like an outer local and like a field of its owner
/// is D-SHADOWS-FIELD alone, as the outer one is: one name, one diagnostic
/// per token (review rv15 L4).
#[test]
fn a_nested_local_named_like_a_field_is_shadows_field_alone() {
    let src = "game G { target: dmg, edition: 1 }\nsprite dot 8x8 (d)\nactor Hero 8x8 sprite dot {\n  hp: u8 = 3\n  every frame {\n    let hp: u8 = 1\n    if hp > 0 {\n      let hp: u8 = 2\n    }\n  }\n}\n";
    let codes: Vec<String> = all(src)
        .into_iter()
        .map(|d| {
            let (code, rest) = d.split_once(':').unwrap_or(("", ""));
            format!("{code} {}", rest.rsplit(':').nth(1).unwrap_or(""))
        })
        .collect();
    assert_eq!(codes, vec!["D-SHADOWS-FIELD 6", "D-SHADOWS-FIELD 8"]);
}

#[test]
fn two_locals_in_one_scope_stay_member_twice_alone() {
    let src = "proc p() {\n  let x: u8 = 1\n  let x: u8 = 2\n}\n";
    let codes: Vec<String> = all(src)
        .into_iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(codes, vec!["D-MEMBER-TWICE"]);
}
