//! The resolver over Core (design part 12 ▸ The typed AST, guarantee 3):
//! every name's slot or declaration, hidden temporaries included, and
//! the name diagnostics, code, span and wording, frozen from the walk's
//! (`resolves_with`).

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

/// Asserts the resolver reports `want` for `src`, and the checker those
/// as its name diagnostics. `want` is frozen from the walk's name checks,
/// which this compared the resolver with until 71b66752 deleted them (the
/// checker's name codes are the resolver's since, so comparing with them
/// alone compared the resolver with itself: review rv89 F6). Each was the
/// walk's report at 978e8716, `ldh check --json`, but for the guard
/// binder bound twice, which 71b66752 made D-MEMBER-TWICE alone (one
/// fault, one error; resolve/stmt.rs ▸ clause_binding).
fn resolves_with(src: &str, want: &[&str]) {
    assert_eq!(diags(src), want, "{src}");
    assert_eq!(checker_diags(src), want, "{src}");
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
    resolves_with(
        src,
        &[
            "D-SHADOWS-LOCAL 58:60 local gx hides the outer local gx",
            "D-SHADOWS-LOCAL 62:64 local gy hides the outer local gy",
        ],
    );
}

#[test]
fn a_destructuring_let_cannot_see_its_own_binders() {
    resolves_with(
        "proc f() {\n  let (p, q) = (1, p)\n}\n",
        // A value's nearest names are values: the proc f is none (08
        // Revision 1063, leaf `8nOxFM`).
        &["D-UNKNOWN-NAME 30:31 p is not declared"],
    );
}

// ---- the name diagnostics -------------------------------------------------------

#[test]
fn an_unknown_name_is_reported_with_the_nearest() {
    resolves_with(
        "var score: u8 = 0\nproc f() {\n  let x = scor\n}\n",
        &["D-UNKNOWN-NAME 39:43 scor is not declared; nearest: score"],
    );
}

#[test]
fn an_unknown_name_with_none_near() {
    resolves_with(
        "proc f() {\n  let x = zzzzzz\n}\n",
        &["D-UNKNOWN-NAME 21:27 zzzzzz is not declared"],
    );
}

#[test]
fn an_unknown_place_and_callee() {
    let not = ["D-UNKNOWN-NAME 13:20 nothere is not declared"];
    resolves_with("proc f() {\n  nothere = 1\n}\n", &not);
    resolves_with("proc f() {\n  nothere(1)\n}\n", &not);
    resolves_with(
        "proc f() {\n  let x = nothere(1)\n}\n",
        &["D-UNKNOWN-NAME 21:28 nothere is not declared"],
    );
}

#[test]
fn an_unknown_kind_spawned() {
    resolves_with(
        "proc f() {\n  spawn Nope()\n}\n",
        &["D-UNKNOWN-NAME 19:23 Nope is not declared"],
    );
}

#[test]
fn a_local_shadowing_a_field() {
    resolves_with(
        "actor A 8x8 {\n  hp: u8 = 1\n  let hp = 2\n}\n",
        &["D-SHADOWS-FIELD 33:35 local hp shadows field hp"],
    );
}

#[test]
fn a_local_shadowing_a_builtin() {
    resolves_with(
        "proc f() {\n  let ticks = 1\n}\n",
        &["D-SHADOWS-BUILTIN 17:22 let ticks shadows the built-in ticks"],
    );
    resolves_with(
        "actor A 8x8 {\n  let pos = 1\n}\n",
        &["D-SHADOWS-BUILTIN 20:23 let pos shadows the built-in pos"],
    );
}

#[test]
fn a_local_shadowing_an_outer_local_or_parameter() {
    resolves_with(
        "proc f(a: u8) {\n  if true {\n    let a = 1\n  }\n}\n",
        &["D-SHADOWS-LOCAL 36:37 local a hides the parameter a"],
    );
    resolves_with(
        "proc f(i: u8) {\n  for i in 0..3 {\n  }\n}\n",
        &["D-SHADOWS-LOCAL 22:23 local i hides the parameter i"],
    );
    resolves_with(
        "proc f(i: u8) {\n  let a: u8[3] = [for i in 0..3: i]\n}\n",
        &["D-SHADOWS-LOCAL 38:39 local i hides the parameter i"],
    );
}

#[test]
fn a_local_bound_twice_in_one_scope() {
    resolves_with(
        "proc f() {\n  let a = 1\n  let a = 2\n}\n",
        &["D-MEMBER-TWICE 29:30 a is named twice in one scope of proc f"],
    );
}

#[test]
fn a_guard_binder_bound_twice() {
    resolves_with(
        "var o: u8? = none\nproc f() {\n  let v = 1\n  guard let v = o else {\n    return\n  }\n}\n",
        &["D-MEMBER-TWICE 53:54 v is named twice in one scope of proc f"],
    );
}

#[test]
fn an_unwrap_in_place_of_a_field_or_a_var() {
    resolves_with(
        "var o: u8? = none\nproc f() {\n  if let o {\n  }\n}\n",
        &[
            "D-UNWRAP-NOT-LOCAL 38:39 let o unwraps a top-level var, which anything may write between statements",
        ],
    );
    resolves_with(
        "actor A 8x8 {\n  t: A? = none\n  if let t {\n  }\n}\n",
        &[
            "D-UNWRAP-NOT-LOCAL 38:39 let t unwraps a field, which anything may write between statements",
        ],
    );
}
