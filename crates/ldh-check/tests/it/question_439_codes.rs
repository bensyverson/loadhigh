//! Question 439 (rulings ▸ Eighty-second round 10; leaf `m8SnsW`): six user
//! errors the elaborator refused only as D-CHECKER-GAP get a real code. A
//! tuple pattern of another type, `for` over a value that is no sequence
//! and a value returned from no result are D-TYPE-MISMATCH with a place of
//! their own; a payload pattern on an enum member or of the wrong count is
//! D-ARG-COUNT worded for patterns; `if let B` of a single kind is
//! D-NEVER-NONE with the remedy `test B.alive`.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Every diagnostic `src` draws: its code, the text it spans, its message
/// and its remedy, sorted.
fn diags(src: &str) -> Vec<(String, String, String, String)> {
    let mut out: Vec<_> = ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code.name().to_owned(),
                src[d.primary.start..d.primary.end].to_owned(),
                d.message.clone(),
                d.remedy.clone().unwrap_or_default(),
            )
        })
        .collect();
    out.sort();
    out
}

fn one(code: &str, span: &str, message: &str, remedy: &str) -> (String, String, String, String) {
    (
        code.to_owned(),
        span.to_owned(),
        message.to_owned(),
        remedy.to_owned(),
    )
}

const PATTERN_REMEDY: &str = "convert it (as), or change the declaration";

#[test]
fn a_tuple_pattern_of_another_type_is_a_type_mismatch() {
    let src = "proc p(m: u8) {\n  match m {\n    (a, b) => {}\n    _ => {}\n  }\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "(a, b)",
            "expected u8 in a match pattern, found v2 ((a, b))",
            PATTERN_REMEDY
        )]
    );
    // D-NEVER-NONE for a value of no optional type stands
    // beside it (elab/never_none.rs takes a tuple of binders for a
    // pattern that cannot fail).
    let src = "proc p(m: u8) {\n  if let (a, b) = m {\n  }\n}\n";
    let got = diags(src);
    assert!(
        got.contains(&one(
            "D-TYPE-MISMATCH",
            "(a, b)",
            "expected u8 in an if let pattern, found v2 ((a, b))",
            PATTERN_REMEDY
        )),
        "{got:#?}"
    );
}

#[test]
fn a_tuple_pattern_of_three_against_a_vector_is_a_type_mismatch() {
    let src = "proc p(v: v2) {\n  match v {\n    (a, b, c) => {}\n    _ => {}\n  }\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "(a, b, c)",
            "expected v2 in a match pattern, found a tuple of 3 ((a, b, c))",
            PATTERN_REMEDY
        )]
    );
}

#[test]
fn a_for_loop_over_a_value_that_is_no_sequence_is_a_type_mismatch() {
    for (ty, got) in [("bool", "bool"), ("u8", "u8")] {
        let src =
            format!("var n: u8 = 0\nproc p(b: {ty}) {{\n  for x in b {{\n    n = 1\n  }}\n}}\n");
        assert_eq!(
            diags(&src),
            [one(
                "D-TYPE-MISMATCH",
                "b",
                &format!("expected an array, a pool or a range in for, found {got} (b)"),
                "loop over a range (for i in 0..n), an array or a pool"
            )],
            "{ty}"
        );
    }
}

#[test]
fn a_value_returned_from_a_callable_with_no_result_is_a_type_mismatch() {
    let src = "proc p() {\n  return 3\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "3",
            "expected no value in return of proc p, found u8 (3)",
            "write return alone, or declare proc p's result type (-> u8)"
        )]
    );
    let src = "task t() {\n  wait 1\n  return true\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "true",
            "expected no value in return of task t, found bool (true)",
            "write return alone, or declare task t's result type (-> bool)"
        )]
    );
}

#[test]
fn a_value_returned_from_a_script_or_handler_is_a_type_mismatch() {
    let src = "scene Main {\n  return 3\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "3",
            "expected no value in return of scene Main, found u8 (3)",
            "write return alone: scene Main has no result"
        )]
    );
    let src = "actor A 8x8 {\n  hp: u8 = 1\n  every frame {\n    return 3\n  }\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-TYPE-MISMATCH",
            "3",
            "expected no value in return of actor A, handler every frame, found u8 (3)",
            "write return alone: actor A, handler every frame has no result"
        )]
    );
}

#[test]
fn a_payload_pattern_on_an_enum_member_is_an_arg_count() {
    let src = "enum Mood { calm, angry }\nproc p(m: Mood) {\n  match m {\n    .calm(x) => {}\n    _ => {}\n  }\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-ARG-COUNT",
            ".calm(x)",
            "Mood.calm takes no payload; this pattern names 1",
            "write .calm, without parentheses"
        )]
    );
}

#[test]
fn a_variant_pattern_of_the_wrong_count_is_an_arg_count() {
    let cases = [
        (
            "Hit(n: u8)",
            ".Hit(x, y)",
            "A.Hit takes 1 field; this pattern names 2",
            // Leaf Q21x4z (review rv83b F3): `_` first, so the remedy cannot
            // shadow a local named like the field.
            "write one pattern per field: .Hit(_) to ignore the payload, or .Hit(n) to bind it",
        ),
        (
            "Hit(n: u8, m: u8)",
            "A.Hit(x)",
            "A.Hit takes 2 fields; this pattern names 1",
            "write one pattern per field: A.Hit(_, _) to ignore the payload, or A.Hit(n, m) to bind it",
        ),
    ];
    for (variant, pattern, message, remedy) in cases {
        let src = format!(
            "union A {{ {variant}, Miss }}\nproc p(a: A) {{\n  match a {{\n    {pattern} => {{}}\n    _ => {{}}\n  }}\n}}\n"
        );
        assert_eq!(
            diags(&src),
            [one("D-ARG-COUNT", pattern, message, remedy)],
            "{pattern}"
        );
    }
    let src = "union A { Hit(n: u8), Miss }\nproc p(a: A) {\n  match a {\n    .Miss(x) => {}\n    _ => {}\n  }\n}\n";
    assert_eq!(
        diags(src),
        [one(
            "D-ARG-COUNT",
            ".Miss(x)",
            "A.Miss takes no payload; this pattern names 1",
            "write .Miss, without parentheses"
        )]
    );
}

const KIND: &str = "actor B 8x8 {\n  hp: u8 = 1\n}\n";

#[test]
fn if_let_of_a_single_kind_is_never_none() {
    let src = format!("{KIND}proc p() {{\n  if let B {{\n  }}\n}}\n");
    assert_eq!(
        diags(&src),
        [one(
            "D-NEVER-NONE",
            "let B",
            "B cannot be none here (its type is B), so let B always holds",
            "test B.alive"
        )]
    );
    let src = format!("{KIND}proc p() {{\n  guard let B else {{ return }}\n}}\n");
    assert_eq!(
        diags(&src),
        [one(
            "D-NEVER-NONE",
            "let B",
            "B cannot be none here (its type is B), so let B always holds",
            "test B.alive"
        )]
    );
}

/// The same rule reaches `if let b = B`, whose value is the same single
/// kind's name; it keeps its D-SINGLE-KIND-UNGUARDED, since it reads `B`.
#[test]
fn if_let_binding_a_single_kind_is_never_none() {
    let src = format!("{KIND}proc p() {{\n  if let b = B {{\n  }}\n}}\n");
    let got = diags(&src);
    assert!(
        got.contains(&one(
            "D-NEVER-NONE",
            "let b = B",
            "B cannot be none here (its type is B), so let b = B always holds",
            "test B.alive"
        )),
        "{got:#?}"
    );
}

/// The other places each rule reaches: a pair loop, a payload pattern in
/// `if let` and `guard let`, and a return from a `fn` with no result and
/// from a test, each one diagnostic at its own span.
#[test]
fn the_rules_reach_every_form_that_binds_or_returns() {
    let src = "enum Mood { calm, angry }\nunion A { Hit(n: u8), Miss }\nvar n: u8 = 0\nproc p(b: bool, m: Mood, a: A) {\n  for (i, x) in b {\n    n = 1\n  }\n  if let .calm(x) = m {\n  }\n  guard let .Hit(x, y) = a else { return }\n}\nfn f() {\n  return 3\n}\ntest t \"x\" {\n  return 3\n}\n";
    let got: Vec<(String, String)> = diags(src)
        .into_iter()
        .map(|(code, span, ..)| (code, span))
        .collect();
    let want = [
        ("D-ARG-COUNT", ".Hit(x, y)"),
        ("D-ARG-COUNT", ".calm(x)"),
        ("D-TYPE-MISMATCH", "3"),
        ("D-TYPE-MISMATCH", "3"),
        ("D-TYPE-MISMATCH", "b"),
    ]
    .map(|(c, s)| (c.to_owned(), s.to_owned()));
    assert_eq!(got, want);
}
