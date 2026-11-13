//! Rulings ▸ Seventy-third round 6 and 7, in both checkers.
//!
//! 6. `kill` of an optional reference (`kill bs[0]`, `kill c` with `c:
//!    Ball?`, `kill self.mate`, `kill b?.mate`) is D-OPTIONAL-UNCHECKED
//!    until narrowed, as any other use of an optional is (question 392
//!    (a)). The flow walk judges it (optional_flow.rs), so the elaborator,
//!    which narrows nothing, leaves it to that walk as it does a field read
//!    through an optional.
//! 7. A local may not hold a ring's `T?` unnarrowed (question 425 (a)):
//!    `let m = h.pop()` is D-OPTIONAL-RESULT, `let m = h.pop() else { … }`
//!    and `?? d` stand. A ring of references or of `Dir` gives a storable
//!    optional (the optional-chaining design ▸ P2), which a local may hold.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};
use ldh_diag::Diagnostic;

const BALLS: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar g: Ball? = none\n";
const RINGS: &str = "var n: u8 = 0\nenum Act { Up, Down }\nvar hist: ring<u8, 4>\nvar acts: ring<Act, 4>\nvar dirs: ring<Dir, 4>\nvar d: Dir? = none\n";

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// The checker's diagnostics (today's, merged with the elaborator's judge
/// codes in shadow mode).
fn full(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&[parse(src)]).diagnostics
}

/// Each as `line:col CODE message | remedy`.
fn shown(src: &str) -> Vec<String> {
    full(src)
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
fn clean(src: &str) {
    let got = shown(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn one(src: &str) -> String {
    let got = shown(src);
    assert_eq!(got.len(), 1, "want one diagnostic, got {got:#?}\n{src}");
    got.into_iter().next().unwrap()
}

fn balls(body: &str) -> String {
    format!("{BALLS}{body}")
}

fn rings(body: &str) -> String {
    format!("{RINGS}proc w() {{\n{body}}}\n")
}

fn probe(src: &str) -> ProgramProbe {
    elaborated(&[parse(src)])
}

// ---- 6: kill of an optional reference ---------------------------------------

#[test]
fn killing_a_pool_subscript_is_unchecked() {
    assert_eq!(
        one(&balls("proc a() {\n  kill bs[0]\n}\n")),
        "8:8 D-OPTIONAL-UNCHECKED bs[0] may be none here (its type is Ball?) | unwrap it: if let b = bs[0] { kill b }"
    );
}

#[test]
fn killing_an_optional_parameter_is_unchecked() {
    assert_eq!(
        one(&balls("proc a(c: Ball?) {\n  kill c\n}\n")),
        "8:8 D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }"
    );
}

#[test]
fn killing_a_spawned_local_names_the_spawn() {
    assert_eq!(
        one(&balls(
            "proc a() {\n  let c = spawn Ball() in bs\n  kill c\n}\n"
        )),
        "9:8 D-OPTIONAL-UNCHECKED c may be none here (spawn in bs can fail) | unwrap it: if let c { … }, or guard let c else { … }, or use spawn … else { }"
    );
}

#[test]
fn killing_an_optional_global_or_field_binds_it_first() {
    assert_eq!(
        one(&balls("proc a() {\n  kill g\n}\n")),
        "8:8 D-OPTIONAL-UNCHECKED g may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = g { … }"
    );
    // A field is narrowed within one statement only, so a test in the
    // statement before does not reach the kill.
    assert_eq!(
        one(&balls(
            "proc a(b: Ball) {\n  if b.mate != none {\n    kill b.mate\n  }\n}\n"
        )),
        "9:10 D-OPTIONAL-UNCHECKED b.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = b.mate { … }"
    );
}

#[test]
fn killing_a_chain_ending_in_a_reference_is_unchecked() {
    assert_eq!(
        one(&balls("proc a(x: Ball?) {\n  kill x?.mate\n}\n")),
        "8:8 D-OPTIONAL-UNCHECKED x?.mate may be none here (its type is Ball?) | unwrap it: if let b = x?.mate { kill b }"
    );
}

#[test]
fn a_kill_through_an_unchecked_link_reports_that_link_alone() {
    // 08 Revision 87: a place reports only its first unchecked link.
    let got = one(&balls("proc a(x: Ball?) {\n  kill x.mate\n}\n"));
    assert!(
        got.starts_with("8:8 D-OPTIONAL-UNCHECKED x may be none here"),
        "{got}"
    );
}

#[test]
fn a_narrowed_kill_is_clean() {
    for body in [
        "proc a(c: Ball?) {\n  if let c {\n    kill c\n  }\n}\n",
        "proc a(c: Ball?) {\n  if let c {\n    kill c\n  }\n}\n",
        "proc a(c: Ball?) {\n  guard let c else {\n    return\n  }\n  kill c\n}\n",
        "proc a(c: Ball?) {\n  guard let c else {\n    return\n  }\n  kill c\n}\n",
        "proc a() {\n  if let b = bs[0] {\n    kill b\n  }\n}\n",
        "proc a() {\n  if let t = g {\n    kill t\n  }\n}\n",
        "proc a(x: Ball?) {\n  if let m = x?.mate {\n    kill m\n  }\n}\n",
        "proc a(b: Ball) {\n  kill b\n}\n",
        "proc a() {\n  for b in bs {\n    kill b\n  }\n}\n",
    ] {
        clean(&balls(body));
    }
}

#[test]
fn a_wait_ends_the_narrowing_a_kill_needs() {
    let src =
        balls("task t(c: Ball?) {\n  guard let c else {\n    return\n  }\n  wait 1\n  kill c\n}\n");
    assert_eq!(
        one(&src),
        "12:8 D-OPTIONAL-UNCHECKED c may be none here (checked before wait 1 (:11)) | check it again after the wait: if let c { … }, or guard let c else { … }"
    );
}

#[test]
fn the_elaborator_kills_an_unwrapped_name_and_refuses_an_unchecked_one() {
    // This was the elaborator's defect "flow narrowing is not elaborated"
    // for `if c != none { kill c }`; since rulings ▸ Seventy-sixth round 1
    // only `if let` and `guard let` unwrap, into a plain reference, and the
    // elaborator refuses an unchecked kill itself, worded as today's.
    let p = probe(&balls(
        "proc a(c: Ball?) {\n  if let c {\n    kill c\n  }\n}\n",
    ));
    assert!(p.old_clean, "{:?}", p.earlier);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.program.expect("a typed AST").contains("kill c"));
    let p = probe(&balls("proc a(c: Ball?) {\n  kill c\n}\n"));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-UNCHECKED [c] c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }"
        ]
    );
    // A pool's subscript never narrows (the optional-chaining design ▸
    // P4), so no flow is needed: the elaborator gives the flow walk's
    // D-OPTIONAL-UNCHECKED itself, worded alike, and no defect (review
    // rv64b F2; this half asserted the defect before). `old_clean` is not
    // asserted: in shadow mode the probe reads today's error, identical to
    // the elaborator's, as the elaborator's own (project/gotchas.md).
    let p = probe(&balls("proc a() {\n  kill bs[0]\n}\n"));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-UNCHECKED [bs[0]] bs[0] may be none here (its type is Ball?) | unwrap it: if let b = bs[0] { kill b }"
        ]
    );
}

#[test]
fn the_elaborator_kills_an_if_let_binder() {
    let p = probe(&balls(
        "proc a() {\n  if let b = bs[0] {\n    kill b\n  }\n}\n",
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    let t = p.program.expect("a typed AST");
    assert!(t.contains("kill b"), "{t}");
}

// ---- 7: a ring's T? held in a local ------------------------------------------

#[test]
fn a_local_holding_a_pop_is_refused() {
    assert_eq!(
        one(&rings(
            "  let m = hist.pop()\n  if let m {\n    n = m\n  }\n"
        )),
        "8:11 D-OPTIONAL-RESULT hist.pop() may be none, so it cannot be stored in m | unwrap it: let m = hist.pop() else { … }, or give a default: let m = hist.pop() ?? 0"
    );
}

#[test]
fn a_var_holding_a_top_is_refused() {
    assert_eq!(
        one(&rings("  var m = hist.top()\n  n = m ?? 0\n")),
        "8:11 D-OPTIONAL-RESULT hist.top() may be none, so it cannot be stored in m | unwrap it: let m = hist.top() else { … }, or give a default: let m = hist.top() ?? 0"
    );
}

#[test]
fn a_ring_of_a_type_with_no_default_offers_the_unwrapping_alone() {
    assert_eq!(
        one(&rings("  let a = acts.pop()\n")),
        "8:11 D-OPTIONAL-RESULT acts.pop() may be none, so it cannot be stored in a | unwrap it: let a = acts.pop() else { … }"
    );
}

#[test]
fn a_destructured_component_holding_a_top_is_refused() {
    // 03:28: each name is typed as `let p = hist.top()` would type it.
    let got = shown(&rings("  let (p, q) = (hist.top(), 1)\n  n = q\n"));
    assert!(
        got.iter().any(|g| g.starts_with(
            "8:17 D-OPTIONAL-RESULT hist.top() may be none, so it cannot be stored in p"
        )),
        "{got:#?}"
    );
}

#[test]
fn a_narrowed_or_defaulted_ring_result_stands() {
    for body in [
        "  let m = hist.pop() else {\n    return\n  }\n  n = m\n",
        "  let m = hist.pop() ?? 0\n  n = m\n",
        "  n = hist.pop() ?? 0\n",
        "  n = (hist.top() ?? 0) + 1\n",
        "  guard let m = hist.top() else {\n    return\n  }\n  n = m\n",
        "  if let m = hist.top() {\n    n = m\n  }\n",
        // A `Dir?` is a storable optional (03:41), so a local may hold it.
        "  let x = dirs.pop()\n  d = x\n",
    ] {
        clean(&rings(body));
    }
}

#[test]
fn a_ring_of_references_gives_a_storable_optional() {
    clean(&balls(
        "var keep: ring<Ball, 4>\nproc a() {\n  let k = keep.pop()\n  if let k {\n    k.hp = 2\n  }\n}\n",
    ));
}

#[test]
fn the_elaborator_refuses_a_local_holding_a_pop_in_the_same_words() {
    let p = probe(&rings(
        "  let m = hist.pop()\n  if let m {\n    n = m\n  }\n",
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-RESULT [hist.pop()] hist.pop() may be none, so it cannot be stored in m | unwrap it: let m = hist.pop() else { … }, or give a default: let m = hist.pop() ?? 0"
        ]
    );
    let p = probe(&rings("  let (p, q) = (hist.top(), 1)\n  n = q\n"));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-RESULT [hist.top()] hist.top() may be none, so it cannot be stored in p | unwrap it: let p = hist.top() else { … }, or give a default: let p = hist.top() ?? 0"
        ]
    );
}

#[test]
fn the_elaborator_types_a_narrowed_ring_result() {
    for body in [
        "  let m = hist.pop() else {\n    return\n  }\n  n = m\n",
        "  let m = hist.pop() ?? 0\n  n = m\n",
        "  let x = dirs.pop()\n  d = x\n",
    ] {
        let p = probe(&rings(body));
        assert!(p.defects.is_empty(), "{body}: {:?}", p.defects);
        assert!(p.diags.is_empty(), "{body}: {:?}", p.diags);
        assert!(p.program.is_some(), "{body}: {:?}", p.earlier);
    }
}

#[test]
fn a_pop_hoisted_from_an_expression_is_no_longer_fixed() {
    // The hoist would bind `let p = hist.pop()`, a local holding the
    // ring's `T?`, which ruling 7 refuses: the fix is withheld, and the
    // remedy names the forms a local may take.
    let src = rings("  n = 1 + (hist.pop() ?? 0)\n");
    let ds = full(&src);
    assert_eq!(ds.len(), 1, "{:#?}", shown(&src));
    assert_eq!(ds[0].code.name(), "D-PROC-IN-EXPRESSION");
    assert!(ds[0].fixes.is_empty(), "{:?}", ds[0].fixes);
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some(
            "let p = hist.pop() ?? … or let p = hist.pop() else { … } on the line before; a proc is a statement or a whole right-hand side"
        )
    );
}
