//! The resolver over Core (design part 12 ▸ The typed AST, guarantee 3):
//! every name's slot or declaration, hidden temporaries included, and
//! today's name diagnostics in today's code, span and wording, compared
//! with today's checker on the same program.

use ldh_check::core_lang::debug::resolved;

/// Every name the resolver resolved in `src`, in walk order, as `name ->
/// what`, a hidden node marked `(hidden)`.
fn names(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let r = resolved(&parses);
    assert!(r.drift.is_empty(), "{:?}", r.drift);
    r.names
}

fn line(d: &ldh_diag::Diagnostic) -> String {
    format!(
        "{} {}:{} {}",
        d.code.name(),
        d.primary.start,
        d.primary.end,
        d.message
    )
}

/// The codes of name resolution, which the resolver reports.
const NAME_CODES: &[&str] = &[
    "D-UNKNOWN-NAME",
    "D-SHADOWS-FIELD",
    "D-SHADOWS-BUILTIN",
    "D-SHADOWS-LOCAL",
    "D-MEMBER-TWICE",
    "D-UNWRAP-NOT-LOCAL",
];

/// The resolver's diagnostics of `src`, sorted, each once (today's checker
/// drops a diagnostic reported twice; lib.rs ▸ check).
fn diags(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let mut out: Vec<String> = resolved(&parses).diagnostics.iter().map(line).collect();
    out.sort();
    out.dedup();
    out
}

/// Today's checker's diagnostics of the name codes, in the same form.
fn checker_diags(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let mut out: Vec<String> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| NAME_CODES.contains(&d.code.name()))
        .map(line)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Asserts the resolver reports what today's checker reports, and that
/// this is not nothing.
fn same_as_today(src: &str) {
    let ours = diags(src);
    assert!(!ours.is_empty(), "no diagnostic for\n{src}");
    assert_eq!(ours, checker_diags(src), "{src}");
}

// ---- slots ----------------------------------------------------------------------

#[test]
fn locals_and_parameters_have_slots() {
    let src = "proc f(a: u8, b: u8) {\n  let c = a\n  var d = c\n  d = b\n}\n";
    assert_eq!(
        names(src),
        [
            "a -> param 0",
            "c -> local 0",
            "d -> local 1",
            "b -> param 1"
        ]
    );
}

#[test]
fn hidden_temporaries_have_slots() {
    let src = "record R { hp: u8 }\nvar a: R[4]\nvar i: u8 = 0\nproc f() {\n  let k = 1\n  a[i + 1].hp += 2\n}\n";
    let got = names(src);
    // `k` is slot 0, the hidden index slot 1: its binding and both reads.
    assert_eq!(
        got.iter().filter(|n| *n == "%0 (hidden) -> temp 1").count(),
        2,
        "{got:?}"
    );
}

// ---- the order a bare name looks in ---------------------------------------------

#[test]
fn a_bare_name_finds_field_then_actor_field_then_declaration_then_builtin() {
    let src = "var score: u8 = 0\nactor Ball 8x8 {\n  hp: u8 = 3\n  let a = hp\n  let b = pos\n  let c = score\n  let d = ticks\n  let e = self\n}\n";
    assert_eq!(
        names(src),
        [
            "hp -> owner field",
            "pos -> actor field",
            "score -> item Var",
            "ticks -> builtin",
            "self -> self",
        ]
    );
}

#[test]
fn a_local_hides_a_declaration_of_its_name() {
    let src = "var score: u8 = 0\nproc f() {\n  let score = 1\n  let x = score\n}\n";
    assert_eq!(names(src), ["score -> local 0"]);
}

#[test]
fn a_guard_binder_escapes_into_the_rest_of_the_block() {
    let src = "var o: u8? = none\nproc f() {\n  guard let v = o else {\n    return\n  }\n  let w = v\n}\n";
    assert_eq!(names(src), ["o -> item Var", "v -> local 0"]);
}

#[test]
fn an_untyped_constant_is_resolved_at_its_inlined_use() {
    let src = "let K = 2\nvar x: u8 = 0\nproc f() {\n  x = K\n}\n";
    assert_eq!(names(src), ["x -> item Var", "K -> item Const"]);
}

#[test]
fn clamps_made_callees_are_the_builtins_whatever_a_local_is_named() {
    // `min` and `max` are no guarded names, so a local may take them; the
    // calls `clamp` became still mean the built-ins.
    let src = "var x: u8 = 0\nproc f() {\n  let min = 1\n  x = clamp(x, 0, 9)\n}\n";
    let got = names(src);
    assert!(
        got.contains(&"min (hidden) -> builtin".to_owned()),
        "{got:?}"
    );
    assert!(
        got.contains(&"max (hidden) -> builtin".to_owned()),
        "{got:?}"
    );
}

// ---- a destructuring let --------------------------------------------------------

#[test]
fn a_destructuring_let_reads_its_values_before_it_binds_a_swap() {
    let src = "proc f() {\n  let gx = 1\n  let gy = 2\n  if true {\n    let (gx, gy) = (gy, gx)\n  }\n}\n";
    // The values are the outer locals, slots 1 and 0, not the new 2 and 3.
    assert_eq!(names(src), ["gy -> local 1", "gx -> local 0"]);
    same_as_today(src);
}

#[test]
fn a_destructuring_let_cannot_see_its_own_binders() {
    same_as_today("proc f() {\n  let (p, q) = (1, p)\n}\n");
}

// ---- today's name diagnostics ---------------------------------------------------

#[test]
fn an_unknown_name_is_reported_with_the_nearest() {
    same_as_today("var score: u8 = 0\nproc f() {\n  let x = scor\n}\n");
}

#[test]
fn an_unknown_name_with_none_near() {
    same_as_today("proc f() {\n  let x = zzzzzz\n}\n");
}

#[test]
fn an_unknown_place_and_callee() {
    same_as_today("proc f() {\n  nothere = 1\n}\n");
    same_as_today("proc f() {\n  nothere(1)\n}\n");
    same_as_today("proc f() {\n  let x = nothere(1)\n}\n");
}

#[test]
fn an_unknown_kind_spawned() {
    same_as_today("proc f() {\n  spawn Nope()\n}\n");
}

#[test]
fn a_local_shadowing_a_field() {
    same_as_today("actor A 8x8 {\n  hp: u8 = 1\n  let hp = 2\n}\n");
}

#[test]
fn a_local_shadowing_a_builtin() {
    same_as_today("proc f() {\n  let ticks = 1\n}\n");
    same_as_today("actor A 8x8 {\n  let pos = 1\n}\n");
}

#[test]
fn a_local_shadowing_an_outer_local_or_parameter() {
    same_as_today("proc f(a: u8) {\n  if true {\n    let a = 1\n  }\n}\n");
    same_as_today("proc f(i: u8) {\n  for i in 0..3 {\n  }\n}\n");
    same_as_today("proc f(i: u8) {\n  let a: u8[3] = [for i in 0..3: i]\n}\n");
}

#[test]
fn a_local_bound_twice_in_one_scope() {
    same_as_today("proc f() {\n  let a = 1\n  let a = 2\n}\n");
}

#[test]
fn a_guard_binder_bound_twice() {
    same_as_today(
        "var o: u8? = none\nproc f() {\n  let v = 1\n  guard let v = o else {\n    return\n  }\n}\n",
    );
}

#[test]
fn an_unwrap_in_place_of_a_field_or_a_var() {
    same_as_today("var o: u8? = none\nproc f() {\n  if let o {\n  }\n}\n");
    same_as_today("actor A 8x8 {\n  t: A? = none\n  if let t {\n  }\n}\n");
}
