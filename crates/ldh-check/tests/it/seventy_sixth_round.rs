//! Rulings ▸ Seventy-sixth round 1, in both checkers: only `if let` and
//! `guard let` unwrap an optional. A comparison with `none`, `b.alive`, a
//! `while` or `wait until` test, a handler's `when`, a `match` arm after
//! `none =>`, `if let s = b` (for `b` itself) and an assignment of a value
//! known to exist no longer narrow; a field read, write or kill through the
//! optional there is D-OPTIONAL-UNCHECKED, its remedy leading with `if let
//! b { … }`, or with `guard let b else { return }` where the use follows an
//! early exit on `b == none`. Comparing with `none` stays a legal `bool`
//! test.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

const HEAD: &str =
    "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar n: u8 = 0\n";

fn src(body: &str) -> String {
    format!("{HEAD}{body}")
}

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Each diagnostic as `line:col CODE message | remedy`.
fn shown(body: &str) -> Vec<String> {
    let s = src(body);
    ldh_check::check(&[parse(&s)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

#[track_caller]
fn clean(body: &str) {
    let got = shown(body);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{body}");
}

#[track_caller]
fn one(body: &str) -> String {
    let got = shown(body);
    assert_eq!(got.len(), 1, "want one diagnostic, got {got:#?}\n{body}");
    got.into_iter().next().unwrap()
}

fn probe(body: &str) -> ProgramProbe {
    elaborated(&[parse(&src(body))])
}

/// The elaborator's own D-OPTIONAL-UNCHECKED, no defect.
#[track_caller]
fn elab_one(body: &str) -> String {
    let p = probe(body);
    assert!(p.defects.is_empty(), "{:?}\n{body}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}\n{body}", p.diags);
    p.diags.into_iter().next().unwrap()
}

const UNCHECKED_B: &str = "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?)";

// ---- today's checker ----------------------------------------------------------

#[test]
fn a_read_inside_if_b_ne_none_is_unchecked_and_offers_if_let() {
    assert_eq!(
        one("proc a(b: Ball?) {\n  if b != none {\n    n = b.hp\n  }\n}\n"),
        format!("9:9 {UNCHECKED_B} | unwrap it: if let b {{ … }}, or give a default: b?.hp ?? 0")
    );
}

#[test]
fn a_read_after_an_early_return_offers_guard_let() {
    assert_eq!(
        one("proc a(b: Ball?) {\n  if b == none {\n    return\n  }\n  n = b.hp\n}\n"),
        format!(
            "11:7 {UNCHECKED_B} | unwrap it: guard let b else {{ return }}, or give a default: b?.hp ?? 0"
        )
    );
}

#[test]
fn a_kill_after_an_early_exit_offers_guard_let_with_that_exit() {
    assert_eq!(
        one(
            "proc a(c: Ball?) {\n  for x in bs {\n    if c == none { break }\n    kill c\n  }\n}\n"
        ),
        "10:10 D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: guard let c else { break }, or if let c { … }"
    );
}

#[test]
fn an_early_exit_reaches_into_a_nested_block() {
    assert_eq!(
        one(
            "proc a(b: Ball?) {\n  if none == b { return }\n  for x in bs {\n    b.hp = 1\n  }\n}\n"
        ),
        format!(
            "10:5 {UNCHECKED_B} | chain it, skipped when none: b?.hp = 1, or unwrap it: guard let b else {{ return }}"
        )
    );
}

#[test]
fn an_early_exit_of_several_statements_shows_an_ellipsis() {
    assert_eq!(
        one("proc a(b: Ball?) {\n  if b == none {\n    n = 0\n    return\n  }\n  n = b.hp\n}\n"),
        format!(
            "12:7 {UNCHECKED_B} | unwrap it: guard let b else {{ … }}, or give a default: b?.hp ?? 0"
        )
    );
}

#[test]
fn every_test_form_no_longer_narrows() {
    for (body, at) in [
        // `&&` and `||`.
        (
            "proc a(b: Ball?) {\n  if b != none && b.hp > 0 {\n    n = 1\n  }\n}\n",
            "8:19",
        ),
        (
            "proc a(b: Ball?) {\n  let f = b == none || b.hp == 0\n  if f {\n    n = 1\n  }\n}\n",
            "8:24",
        ),
        // The `else` of `== none`, and an `else if`.
        (
            "proc a(b: Ball?) {\n  if b == none {\n    n = 0\n  } else {\n    n = b.hp\n  }\n}\n",
            "11:9",
        ),
        (
            "proc a(b: Ball?) {\n  if n > 3 {\n    n = 0\n  } else if b != none {\n    n = b.hp\n  }\n}\n",
            "11:9",
        ),
        // `b.alive` on an optional (question 280).
        (
            "proc a(b: Ball?) {\n  if b.alive {\n    n = b.hp\n  }\n}\n",
            "9:9",
        ),
        // A `while`, inside and after it.
        (
            "task a(b: Ball?) {\n  while b != none {\n    n = b.hp\n    wait 1\n  }\n}\n",
            "9:9",
        ),
        (
            "task a(b: Ball?) {\n  while b == none {\n    wait 1\n  }\n  n = b.hp\n}\n",
            "11:7",
        ),
        // `wait until`.
        (
            "task a(b: Ball?) {\n  wait until b != none\n  n = b.hp\n}\n",
            "9:7",
        ),
        // An `if` expression's branch.
        (
            "proc a(b: Ball?) {\n  n = if b != none { b.hp } else { 0 }\n}\n",
            "8:22",
        ),
        // `if let s = b` binds `s`, not `b`.
        (
            "proc a(b: Ball?) {\n  if let s = b {\n    n = b.hp + s.hp\n  }\n}\n",
            "9:9",
        ),
        // `let s = b else` likewise.
        (
            "proc a(b: Ball?) {\n  let s = b else {\n    return\n  }\n  n = b.hp + s.hp\n}\n",
            "11:7",
        ),
        // An initializer known to exist.
        (
            "proc a(s: Ball) {\n  let t: Ball? = s\n  n = t.hp\n}\n",
            "9:7",
        ),
    ] {
        let got = shown(body);
        assert!(
            got.iter()
                .any(|g| g.starts_with(&format!("{at} D-OPTIONAL-UNCHECKED"))),
            "want D-OPTIONAL-UNCHECKED at {at}, got {got:#?}\n{body}"
        );
    }
}

#[test]
fn a_match_arm_after_none_no_longer_narrows() {
    let got = shown(
        "proc a(b: Ball?) {\n  match b {\n    none => {\n      return\n    }\n    k => {\n      n = k.hp\n    }\n  }\n}\n",
    );
    assert!(
        got.iter()
            .any(|g| g.starts_with("13:11 D-OPTIONAL-UNCHECKED k may be none here")),
        "{got:#?}"
    );
}

#[test]
fn a_field_tested_in_its_own_condition_is_unchecked() {
    assert_eq!(
        one("proc a(x: Ball) {\n  if x.mate != none && x.mate.hp > 0 {\n    n = 1\n  }\n}\n"),
        "8:24 D-OPTIONAL-UNCHECKED x.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = x.mate { … }"
    );
}

#[test]
fn a_kill_of_an_if_tested_by_none_is_unchecked() {
    assert_eq!(
        one("proc a(c: Ball?, d: Ball) {\n  kill if c != none { c } else { d }\n}\n"),
        "8:23 D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }"
    );
}

#[test]
fn if_let_and_guard_let_still_unwrap() {
    for body in [
        "proc a(b: Ball?) {\n  if let b {\n    n = b.hp\n  }\n}\n",
        "proc a(b: Ball?) {\n  guard let b else {\n    return\n  }\n  n = b.hp\n}\n",
        "proc a(b: Ball?) {\n  if let s = b {\n    n = s.hp\n  }\n}\n",
        "proc a(b: Ball?) {\n  if let b, b.hp > 0 {\n    kill b\n  }\n}\n",
        "proc a(b: Ball?) {\n  if n > 3 {\n    n = 0\n  } else if let b {\n    n = b.hp\n  }\n}\n",
        "proc a(b: Ball?) {\n  let s = b else {\n    return\n  }\n  n = s.hp\n}\n",
        // `?.` and `??` stand as they are.
        "proc a(b: Ball?) {\n  n = b?.hp ?? 0\n}\n",
    ] {
        clean(body);
    }
}

#[test]
fn comparing_with_none_stays_a_legal_test() {
    for body in [
        "proc a(b: Ball?) {\n  if b == none {\n    n = 0\n  }\n}\n",
        "proc a(b: Ball?) {\n  let f = b != none\n  if f {\n    n = 1\n  }\n}\n",
        // No narrowing, so a second test is no longer D-NEVER-NONE.
        "proc a(b: Ball?) {\n  if b == none {\n    return\n  }\n  if b != none {\n    n = 1\n  }\n}\n",
        // Nor is a `?.` after a test.
        "proc a(b: Ball?) {\n  if b != none {\n    n = b?.hp ?? 0\n  }\n}\n",
    ] {
        clean(body);
    }
}

#[test]
fn a_test_after_an_unwrap_is_still_never_none() {
    let got =
        one("proc a(b: Ball?) {\n  if let b {\n    if b != none {\n      n = 1\n    }\n  }\n}\n");
    assert!(
        got.starts_with("9:8 D-NEVER-NONE b cannot be none here (already checked)"),
        "{got}"
    );
}

#[test]
fn a_binder_held_across_a_wait_is_still_ref_across_wait() {
    let got = shown(
        "task a(b: Ball?) {\n  if let s = b {\n    wait 1\n    n = s.hp\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    );
    assert!(
        got.iter().any(|g| g.contains("D-REF-ACROSS-WAIT")),
        "{got:#?}"
    );
}

#[test]
fn unwrapping_a_field_is_still_refused() {
    let got = one("var g: Ball? = none\nproc a() {\n  if let g {\n    n = g.hp\n  }\n}\n");
    assert!(got.contains("D-UNWRAP-NOT-LOCAL"), "{got}");
}

// ---- the elaborator -------------------------------------------------------------

#[test]
fn the_elaborator_refuses_a_read_through_an_optional() {
    assert_eq!(
        elab_one("proc a(b: Ball?) {\n  if b != none {\n    n = b.hp\n  }\n}\n"),
        "D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | unwrap it: if let b { … }, or give a default: b?.hp ?? 0"
    );
}

#[test]
fn the_elaborator_offers_guard_let_after_an_early_exit() {
    assert_eq!(
        elab_one("proc a(b: Ball?) {\n  if b == none {\n    return\n  }\n  n = b.hp\n}\n"),
        "D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | unwrap it: guard let b else { return }, or give a default: b?.hp ?? 0"
    );
}

#[test]
fn the_elaborator_refuses_a_write_through_an_optional() {
    assert_eq!(
        elab_one("proc a(b: Ball?) {\n  b.hp = 2\n}\n"),
        "D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | chain it, skipped when none: b?.hp = 2, or unwrap it: if let b { … }"
    );
}

#[test]
fn the_elaborator_names_the_spawn() {
    assert_eq!(
        elab_one("proc a() {\n  let b = spawn Ball() in bs\n  b.hp = 2\n}\n"),
        "D-OPTIONAL-UNCHECKED [b] b may be none here (spawn in bs can fail) | unwrap it: if let b { … }, or guard let b else { … }, or use spawn … else { }, or chain it, skipped when none: b?.hp = 2"
    );
}

#[test]
fn the_elaborator_refuses_a_kill_of_an_optional_name() {
    assert_eq!(
        elab_one("proc a(c: Ball?) {\n  if c == none { return }\n  kill c\n}\n"),
        "D-OPTIONAL-UNCHECKED [c] c may be none here (its type is Ball?) | unwrap it: guard let c else { return }, or if let c { … }"
    );
}

#[test]
fn the_elaborator_refuses_a_field_through_a_field() {
    assert_eq!(
        elab_one("proc a(x: Ball) {\n  n = x.mate.hp\n}\n"),
        "D-OPTIONAL-UNCHECKED [x.mate] x.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = x.mate { … }"
    );
}

#[test]
fn the_elaborator_unwraps_by_if_let_and_guard_let_into_plain_references() {
    for body in [
        "proc a(b: Ball?) {\n  if let b {\n    n = b.hp\n  }\n}\n",
        "proc a(b: Ball?) {\n  guard let b else {\n    return\n  }\n  n = b.hp\n  kill b\n}\n",
        "proc a(b: Ball?) {\n  if let s = b {\n    n = s.hp\n    kill s\n  }\n}\n",
    ] {
        let p = probe(body);
        assert!(p.defects.is_empty(), "{:?}\n{body}", p.defects);
        assert!(p.diags.is_empty(), "{:?}\n{body}", p.diags);
        let t = p.program.expect("a typed AST");
        // A plain reference's member read: no `?.`, no conversion.
        assert!(t.contains(".hp"), "{t}");
        assert!(!t.contains("?."), "{t}");
    }
}

// ---- what the change made reachable -----------------------------------------------

#[test]
fn a_one_line_block_ends_the_write_a_remedy_chains() {
    let want = "chain it, skipped when none: b?.hp = 1, or unwrap it: if let b { … }";
    assert_eq!(
        one("proc a(b: Ball?) {\n  if b != none { b.hp = 1 }\n}\n"),
        format!("8:18 {UNCHECKED_B} | {want}")
    );
    assert_eq!(
        elab_one("proc a(b: Ball?) {\n  if b != none { b.hp = 1 }\n}\n"),
        format!("D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | {want}")
    );
}

#[test]
fn an_if_let_unwraps_its_block_alone_in_both_checkers() {
    let body =
        "proc a(b: Ball?) {\n  if let b {\n    n = 1\n  } else {\n    return\n  }\n  n = b.hp\n}\n";
    let want = "unwrap it: if let b { … }, or give a default: b?.hp ?? 0";
    assert_eq!(one(body), format!("13:7 {UNCHECKED_B} | {want}"));
    assert_eq!(
        elab_one(body),
        format!("D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | {want}")
    );
}

#[test]
fn a_guard_let_in_a_race_branch_ends_with_the_branch_in_both_checkers() {
    let body = "task a(b: Ball?) {\n  race {\n    guard let b else { return }\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    n = b.hp\n  }\n}\n";
    let want = "unwrap it: if let b { … }, or give a default: b?.hp ?? 0";
    assert_eq!(one(body), format!("14:9 {UNCHECKED_B} | {want}"));
    assert_eq!(
        elab_one(body),
        format!("D-OPTIONAL-UNCHECKED [b] b may be none here (its type is Ball?) | {want}")
    );
}

#[test]
fn alive_on_an_optional_stays_a_test_in_both_checkers() {
    // No narrowing reaches the `else if`, so `b` there is the optional:
    // `b.alive` is a test of it, false for none, and no access.
    let body = "proc a(b: Ball?) {\n  if b == none {\n    n = 9\n  } else if b.alive {\n    n = 8\n  }\n}\n";
    clean(body);
    let p = probe(body);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.program.expect("a typed AST").contains(".alive"));
}

#[test]
fn an_unwrap_of_a_kind_nothing_kills_outlives_a_wait() {
    clean("task a(b: Ball?) {\n  guard let b else { return }\n  wait 1\n  n = b.hp\n}\n");
    clean(
        "task a(c: Ball?) {\n  guard let c else { return }\n  let b = c\n  wait 1\n  n = b.hp\n}\n",
    );
}
