//! The walk's typing is deleted (question 428 (c), leaf `n3OK3g`, last
//! slice; design part 12 ▸ Where the checks no judge owns live): its last
//! reports are the elaborator's, with the walk's wording, span and fix,
//! each kept beside any other error, and its repeats of one fault are gone.

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

/// The elaborator's own diagnostics for `src`, as `CODE [text] message |
/// remedy`.
fn elaborators(src: &str) -> Vec<String> {
    ldh_check::core_lang::debug::elaborated(&parses(src)).diags
}

/// The checker's diagnostics for `src`, as `CODE [text] message | remedy`.
fn all(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} [{}] {} | {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The text `src` reads once the fixes of every diagnostic of `code` are
/// applied.
fn fixed(src: &str, code: &str) -> String {
    let ds = ldh_check::check(&parses(src)).diagnostics;
    let mut edits: Vec<(usize, usize, String)> = ds
        .iter()
        .filter(|d| d.code.name() == code)
        .flat_map(|d| d.fixes.iter())
        .map(|f| (f.span.start, f.span.end, f.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

fn has(got: &[String], want: &str) {
    assert!(
        got.iter().any(|d| d.starts_with(want)),
        "want {want}\n{got:#?}"
    );
}

fn count(got: &[String], code: &str) -> usize {
    got.iter().filter(|d| d.starts_with(code)).count()
}

const DIR: &str = "enum Mood { calm, angry }\nunion Act { Run, Fight(target: u8) }\n";

// ---- D-ANNOTATION-NEEDED naming the binder -----------------------------------

#[test]
fn a_member_binding_names_its_binder_and_writes_the_type() {
    let src = format!("{DIR}proc p() {{\n  let e = .angry\n  var r = (.Run)\n}}\n");
    let got = elaborators(&src);
    has(
        &got,
        "D-ANNOTATION-NEEDED [.angry] the type of e is not known here: .angry needs an expected type | write the type: let e: Mood = .angry",
    );
    has(
        &got,
        "D-ANNOTATION-NEEDED [(.Run)] the type of r is not known here: .Run needs an expected type | write the type: var r: Act = (.Run)",
    );
    let out = fixed(&src, "D-ANNOTATION-NEEDED");
    assert!(
        out.contains("let e: Mood = .angry") && out.contains("var r: Act = (.Run)"),
        "{out}"
    );
}

#[test]
fn a_top_level_member_binding_names_its_binder() {
    let src = format!("{DIR}let D = .Fight(target: 1)\n");
    has(
        &elaborators(&src),
        "D-ANNOTATION-NEEDED [.Fight(target: 1)] the type of D is not known here: .Fight needs an expected type | write the type: let D: Act = .Fight(target: 1)",
    );
}

#[test]
fn a_tuple_binding_names_both_vector_types_and_has_no_fix() {
    let src = "proc p() {\n  let q = ((1, 2))\n}\n";
    has(
        &elaborators(src),
        "D-ANNOTATION-NEEDED [((1, 2))] the type of q is not known here: ((1, 2)) needs an expected type | write the type: let q: v2 = ((1, 2)) or let q: vel2 = ((1, 2))",
    );
    assert_eq!(fixed(src, "D-ANNOTATION-NEEDED"), src);
}

#[test]
fn the_binders_report_is_kept_beside_another_error() {
    let src = "proc p() {\n  let q = (1, 2)\n  let z: u8 = true\n}\n";
    let got = all(src);
    has(&got, "D-ANNOTATION-NEEDED [(1, 2)] the type of q");
    has(&got, "D-TYPE-MISMATCH [true]");
}

// ---- a member as an operand -------------------------------------------------

#[test]
fn a_member_in_arithmetic_or_a_cast_needs_an_annotation_with_its_fix() {
    let src = "var x: u8 = 0\nvar s: v2 = (0, 0)\nproc a() {\n  let d = x + .up\n  s += .up\n  let e = .up as u8\n  let f: u8 = .up + 1\n}\n";
    let got = elaborators(src);
    assert_eq!(
        count(
            &got,
            "D-ANNOTATION-NEEDED [.up] the type of .up is not known here: nothing here expects a type | write the type: Dir.up"
        ),
        4,
        "{got:#?}"
    );
    assert_eq!(count(&got, "D-UNKNOWN-NAME"), 0, "{got:#?}");
    let out = fixed(src, "D-ANNOTATION-NEEDED");
    assert_eq!(out.matches("Dir.up").count(), 4, "{out}");
}

#[test]
fn a_member_compared_or_stored_is_typed_by_its_partner() {
    let src = "var x: u8 = 0\nproc a() {\n  let b = x == .up\n  x = .up\n  x += .up\n}\n";
    let got = elaborators(src);
    assert_eq!(
        count(&got, "D-UNKNOWN-NAME [up] u8.up is not declared"),
        3,
        "{got:#?}"
    );
}

// ---- one fault, one error -----------------------------------------------------

#[test]
fn a_destructuring_count_is_the_one_report_beside_another_error() {
    for src in [
        "proc p() {\n  let (a, b) = (1, 2, 3)\n  let z: u8 = true\n}\n",
        "proc p() {\n  let (a, b) = (1, 2, 3) else {\n    return\n  }\n  let z: u8 = true\n}\n",
    ] {
        let got = all(src);
        has(
            &got,
            "D-TYPE-MISMATCH [(1, 2, 3)] expected 2 components in let (a, b), found 3 components",
        );
        let own = elaborators(src);
        assert_eq!(count(&own, "D-ANNOTATION-NEEDED"), 0, "{src}\n{own:#?}");
    }
}

#[test]
fn a_nested_tuple_of_a_destructuring_is_reported_once() {
    let src = "proc p() {\n  let (a, (b, (c, d))) = (1, (2, (3, 4)))\n}\n";
    let got = elaborators(src);
    assert!(count(&got, "D-ANNOTATION-NEEDED") <= 1, "{got:#?}");
}

#[test]
fn rand_in_a_hole_is_the_proc_call_alone() {
    for src in [
        "let T = \"a{rand(0, 3)}\"\n",
        "proc p() {\n  let s = \"a{rand(0, 3)}\"\n}\n",
    ] {
        let got = all(src);
        has(&got, "D-PROC-IN-EXPRESSION");
        let own = elaborators(src);
        assert_eq!(count(&own, "D-ANNOTATION-NEEDED"), 0, "{src}\n{own:#?}");
    }
}

#[test]
fn a_rule_under_a_refused_type_is_the_types_report_alone() {
    let src = "proc q() {\n  let a: u8[5000000000] = [for i in 0..2: 0]\n  let z: u8 = true\n}\n";
    let got = all(src);
    has(&got, "D-LITERAL-RANGE");
    let own = elaborators(src);
    assert_eq!(count(&own, "D-ANNOTATION-NEEDED"), 0, "{own:#?}");
}

/// A member passed to a callee that names nothing is that name's fault.
#[test]
fn a_member_passed_to_an_unknown_callee_is_the_callees_fault() {
    let src = "use std.sound\nproc go() {\n  stop(.wave)\n}\n";
    let got = all(src);
    has(&got, "D-UNKNOWN-NAME");
    let own = elaborators(src);
    assert_eq!(count(&own, "D-ANNOTATION-NEEDED"), 0, "{own:#?}");
}

// ---- a binder declared twice --------------------------------------------------

/// A second `let b = … else` in one scope is D-MEMBER-TWICE, its binder's
/// one report: its clause binds it in a scope of its own first, where `b`
/// read as an outer local (D-SHADOWS-LOCAL beside it).
#[test]
fn a_let_else_binder_declared_twice_in_one_scope_is_member_twice_alone() {
    let src = "proc p(o: u8?) {\n  let b = o else {\n    return\n  }\n  let b = o else {\n    return\n  }\n}\n";
    let got: Vec<String> = ldh_check::core_lang::debug::resolved(&parses(src))
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert_eq!(got, ["D-MEMBER-TWICE"]);
}

// ---- a read through a narrowed name -------------------------------------------

const MATE: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\nvar n: u8 = 0\n";

/// `b.mate.hp` with `b` narrowed reads through `mate`, which may be none:
/// reported once; after a wait, the stale `b` is the one report (review
/// rv66b F1), so the elaborator's D-OPTIONAL-UNCHECKED is not kept beside
/// the flow walk's errors as a moved check's is.
#[test]
fn a_field_through_a_narrowed_name_is_judged_once() {
    let src = format!("{MATE}proc a(b: Ball?) {{\n  if let b {{\n    n = b.mate.hp\n  }}\n}}\n");
    let got = all(&src);
    assert_eq!(
        count(
            &got,
            "D-OPTIONAL-UNCHECKED [b.mate] b.mate may be none here"
        ),
        1,
        "{got:#?}"
    );
    let stale = format!(
        "{MATE}task a(b: Ball?) {{\n  if let b {{\n    wait 1\n    n = b.mate.hp\n  }}\n}}\nproc z(x: Ball) {{\n  kill x\n}}\n"
    );
    let got = all(&stale);
    assert_eq!(count(&got, "D-OPTIONAL-UNCHECKED"), 1, "{got:#?}");
    has(&got, "D-OPTIONAL-UNCHECKED [b] b may be none here");
}

// ---- a chain's links --------------------------------------------------------

const CHAIN: &str = "actor Foe 8x8 {\n  hp: u8 = 1\n  next: Foe? = none\n}\nactor Ball 8x8 {\n  hp: u8 = 1\n  pos: v2 = (0, 0)\n  target: Foe? = none\n  xs: u8[4]\n}\nvar g: u8 = 0\n";

#[test]
fn a_question_dot_after_a_link_that_cannot_be_none_never_skips() {
    let src = format!(
        "{CHAIN}proc p(b: Ball?, c: Ball) {{\n  if let y = b?.pos?.y {{\n    g = 1\n  }}\n  g = c ?.hp\n  c ?.hp = 2\n}}\n"
    );
    let got = elaborators(&src);
    has(
        &got,
        "D-NEVER-NONE [?.] b?.pos cannot be none here (its type is v2), so ?. never skips | write b?.pos.y",
    );
    assert_eq!(
        count(
            &got,
            "D-NEVER-NONE [?.] c cannot be none here (its type is Ball), so ?. never skips | write c.hp"
        ),
        2,
        "{got:#?}"
    );
}

#[test]
fn a_dot_after_an_optional_link_mid_chain_is_unchecked_per_link() {
    let src = format!(
        "{CHAIN}proc p(b: Ball?, f: Foe?) {{\n  g = b?.target.hp ?? 0\n  b?.target.hp = 1\n  g = f?.next.next.hp ?? 0\n}}\n"
    );
    let got = elaborators(&src);
    // The read's fix chains it; the place's (elab/unchecked.rs) binds it.
    has(
        &got,
        "D-OPTIONAL-UNCHECKED [b?.target] b?.target may be none here (its type is Foe?) | chain it: b?.target?.hp",
    );
    assert_eq!(
        count(&got, "D-OPTIONAL-UNCHECKED [b?.target]"),
        2,
        "{got:#?}"
    );
    has(
        &got,
        "D-OPTIONAL-UNCHECKED [f?.next] f?.next may be none here (its type is Foe?)",
    );
    has(
        &got,
        "D-OPTIONAL-UNCHECKED [f?.next.next] f?.next.next may be none here (its type is Foe?)",
    );
}

#[test]
fn a_parenthesized_chain_subscripted_is_unchecked() {
    let src = format!("{CHAIN}proc p(b: Ball?) {{\n  g = (b?.xs)[0]\n}}\n");
    has(
        &elaborators(&src),
        "D-OPTIONAL-UNCHECKED [(b?.xs)] (b?.xs) may be none here (its type is u8[4]?)",
    );
}

// ---- an untyped binder shifted by a variable ---------------------------------

/// `on ping(v)` of an event no declaration names: the event's D-UNKNOWN-NAME
/// is the fault's report, and `v`, untyped by it, draws no second one where
/// it is shifted (the walk's D-ANNOTATION-NEEDED there was that repeat).
#[test]
fn an_undeclared_events_value_shifted_by_a_variable_is_the_events_fault() {
    let src = "var n: u8 = 2\nvar y: u8 = 9\nscene S {\n  on ping(v) {\n    y = v << n\n  }\n  emit ping(3)\n  loop { yield }\n}\n";
    let got = all(src);
    has(&got, "D-UNKNOWN-NAME [ping] ping is not declared");
    assert_eq!(count(&got, "D-ANNOTATION-NEEDED"), 0, "{got:#?}");
}
