//! Review of c1dae46, 60c664d, 1db9e65 and 666338b (rv3): probes. Each
//! asserts the correct behavior; a failing one is a finding.

use ldh_diag::{Code, Diagnostic};

fn diags(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    let mut out = parse.errors().to_vec();
    let parses = [parse];
    out.extend(ldh_check::check(&parses).diagnostics);
    out
}

fn described(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}@{}:{}: {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn assert_no(src: &str, code: Code) {
    let ds = diags(src);
    assert!(
        !ds.iter().any(|d| d.code == code),
        "{src}\n{:#?}",
        described(&ds)
    );
}

#[track_caller]
fn assert_has(src: &str, code: Code) {
    let ds = diags(src);
    assert!(
        ds.iter().any(|d| d.code == code),
        "{src}\n{:#?}",
        described(&ds)
    );
}

/// Applies every fix, later spans first, as `ldh fix` would.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = diags(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    let mut floor = usize::MAX;
    for e in edits {
        if e.span.end > floor {
            continue;
        }
        floor = e.span.start;
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

// ---- 60c664d: `rand` on two literal bounds ---------------------------------

/// A compound assignment has an expected type, the place's (`u16`), as a
/// plain assignment does; `score = rand(0, 300)` is clean, so `+=` must be.
#[test]
fn rv3_rand_in_a_compound_assignment_takes_the_places_type() {
    assert_no(
        "var score: u16 = 0\nproc p() {\n  score += rand(0, 300)\n}\n",
        Code::LiteralRange,
    );
}

/// `let dx = rand(-1, 1)`, a random step, is refused as `-1 does not fit
/// u8`, while `let b = -1` is accepted: rand does not type "as a literal
/// does" with no context (a literal-only `let` is promoted by use, 03).
#[test]
fn rv3_rand_with_a_negative_literal_bound_and_no_context_is_not_refused() {
    assert_no(
        "proc p() {\n  let dx = rand(-1, 1)\n}\n",
        Code::LiteralRange,
    );
}

/// As above, a bound above 255 with no context: `let big = 300` is clean.
#[test]
fn rv3_rand_with_a_wide_literal_bound_and_no_context_is_not_refused() {
    assert_no(
        "var score: u16 = 0\nproc p() {\n  let big = rand(0, 300)\n  score = big\n}\n",
        Code::LiteralRange,
    );
}

/// D-PROC-IN-EXPRESSION's hoist writes `let r = rand(0, 300)`, which has no
/// expected type, so the fixed program gains D-LITERAL-RANGE: the fix's
/// output does not check where the original's only error was the hoist.
#[test]
fn rv3_hoisting_rand_out_of_a_return_yields_a_program_that_checks() {
    let src = "proc roll() -> u16 {\n  return rand(0, 300)\n}\n";
    let ds = diags(src);
    assert_eq!(
        ds.iter().map(|d| d.code).collect::<Vec<_>>(),
        vec![Code::ProcInExpression],
        "{:#?}",
        described(&ds)
    );
    let out = fixed(src);
    assert_no(&out, Code::LiteralRange);
}

/// Sound: an assignment passes the place's type.
#[test]
fn rv3_rand_assigned_to_a_u16_takes_it() {
    assert_no(
        "var score: u16 = 0\nproc p() {\n  score = rand(0, 300)\n}\n",
        Code::LiteralRange,
    );
}

// ---- c1dae46: D-LET-REFUTABLE ----------------------------------------------

/// A one-member enum's member and a one-variant union's variant match every
/// value. 03 (Revision 20) chose "decided by the pattern's shape alone", so
/// this is by design today; ignored until that choice is confirmed against
/// the checker's no-false-positive contract.
#[test]
#[ignore = "design question: 03 Revision 20 refuses these by shape"]
fn rv3_a_let_of_the_only_variant_is_irrefutable() {
    assert_no(
        "union Wrap { Only(v: u8) }\nfn f(w: Wrap) -> u8 {\n  let .Only(v) = w\n  return v\n}\n",
        Code::LetRefutable,
    );
    assert_no(
        "enum One { solo }\nproc p(o: One) {\n  let .solo = o\n}\n",
        Code::LetRefutable,
    );
}

/// Sound: binders, `_` and nested tuples of them are irrefutable.
#[test]
fn rv3_nested_tuples_of_binders_are_irrefutable() {
    assert_no(
        "proc p() {\n  let (a, (b, _)) = (1, (2, 3))\n  let (c) = 3\n}\n",
        Code::LetRefutable,
    );
}

// ---- c1dae46: qualified patterns on a type with no members -------------------

/// `n is Mood.calm` on a `u8` is D-TYPE-MISMATCH, but the same qualified
/// pattern as a match arm on the `u8` is accepted silently.
#[test]
fn rv3_a_match_arm_of_an_enum_on_an_integer_is_refused() {
    assert_has(
        "enum Mood { calm, angry }\nproc p(n: u8) {\n  match n {\n    Mood.calm => {}\n    _ => {}\n  }\n}\n",
        Code::TypeMismatch,
    );
}

// ---- 1db9e65: D-SHADOWS-BUILTIN ----------------------------------------------

/// Sound: an actor's own names are free outside an actor, global ones are
/// guarded everywhere, and inside an actor both are.
#[test]
fn rv3_shadows_builtin_scopes() {
    assert_no(
        "fn f(pos: u8, frame: u8) -> u8 {\n  let self = 1\n  for visible in 0..3 {\n  }\n  return pos\n}\nscene S {\n  on enter {\n    let pos = 1\n  }\n}\n",
        Code::ShadowsBuiltin,
    );
    assert_has("let ticks = 3\n", Code::ShadowsBuiltin);
    assert_has(
        "actor A 8x8 {\n  hp: u8\n  on tick {\n    for flip in 0..3 {\n    }\n  }\n}\n",
        Code::ShadowsBuiltin,
    );
}

// ---- 666338b: pool parameters --------------------------------------------------

/// Sound: a pool parameter is Unknown, so its uses report nothing.
#[test]
fn rv3_a_pool_parameter_absorbs() {
    let src = "actor Shot 8x8 {\n  vel: u8\n}\npool shots: Shot[16] recycle\nproc spray(into: pool Shot) {\n  spawn Shot() in into\n  for b in into {\n    kill b\n  }\n}\nproc fire() {\n  spray(shots)\n}\nscene Play {\n  sprites cycle keep Shot\n}\n";
    let ds = diags(src);
    assert!(ds.is_empty(), "{:#?}", described(&ds));
}
