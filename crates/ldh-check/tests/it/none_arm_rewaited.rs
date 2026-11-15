//! A `none =>` arm in a `match` on an optional is refused (rulings ▸
//! Sixty-first round 1; 03 Revision 104), D-TYPE-MISMATCH at the pattern.
//! A name `guard let` or `if let` unwrapped is optional again after a wait
//! that can kill its kind, so a `none =>` arm on it there is that refusal
//! too; it was D-CHECKER-GAP, since the elaborator types the name as the
//! plain reference and only the flow walk knows the wait ended the
//! unwrapping (leaf `UASDw9`). Where the unwrapping holds, the arm is
//! D-NEVER-NONE's.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// A kind something kills, so a wait can end an unwrapping (lines 1 to 8).
const DECLS: &str = "actor B 8x8 {
  hp: u8 = 1
  every frame {
    kill self
  }
}
var g: u8 = 0
var k: B? = none
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn mismatch(at: &str) -> String {
    format!("{at} D-TYPE-MISMATCH: expected B in a match pattern, found none (none)")
}

#[test]
fn a_none_arm_after_guard_let_and_a_wait_is_the_optionals_refusal() {
    let src = with(
        "task t(b: B?) {\n  guard let b else { return }\n  wait 1\n  match b {\n    none => { g = 3 }\n    _ => { g = 4 }\n  }\n}\n",
    );
    assert_eq!(all(&src), [mismatch("13:5")]);
}

#[test]
fn a_none_arm_after_if_let_and_a_wait_is_the_optionals_refusal() {
    let src = with(
        "task t(b: B?) {\n  if let b {\n    wait 1\n    match b {\n      none => { g = 3 }\n      _ => { g = 4 }\n    }\n  }\n}\n",
    );
    assert_eq!(all(&src), [mismatch("13:7")]);
}

#[test]
fn the_refusal_stands_beside_another_error() {
    let src = with(
        "task t(b: B?) {\n  guard let b else { return }\n  wait 1\n  match b {\n    none => { g = 3 }\n    _ => { g = 4 }\n  }\n  g = true\n}\n",
    );
    let got = all(&src);
    assert!(got.contains(&mismatch("13:5")), "{got:#?}");
    assert_eq!(got.len(), 2, "{got:#?}");
}

#[test]
fn pin_a_none_arm_on_a_plain_optional_is_refused_once() {
    let src =
        with("proc p(b: B?) {\n  match b {\n    none => { g = 1 }\n    _ => { g = 2 }\n  }\n}\n");
    assert_eq!(all(&src), [mismatch("11:5")]);
}

#[test]
fn pin_a_none_arm_where_the_unwrapping_holds_is_never_none_once() {
    let src = with(
        "proc p(b: B?) {\n  guard let b else { return }\n  match b {\n    none => { g = 1 }\n    _ => { g = 2 }\n  }\n}\n",
    );
    assert_eq!(
        all(&src),
        ["12:5 D-NEVER-NONE: b cannot be none here (already checked), so none => never matches"]
    );
}
