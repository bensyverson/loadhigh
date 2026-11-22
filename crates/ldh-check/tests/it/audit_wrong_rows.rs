//! The diagnostics audit's four wrong rows and its one broken fix
//! (project/2026-11-20-diagnostics-audit.md ▸ Part 1; rulings ▸
//! Hundred-twenty-first round; leaf `8nOxFM`): D-LOOP-UNBOUNDED's remedy
//! fills in the loop's own head; D-UNKNOWN-NAME offers only names of the
//! kind its position takes, and knows the slips other languages teach; a
//! wait form written without `await` is D-WAIT-WITHOUT-AWAIT, not a
//! reserved name; D-LET-REASSIGNED carries the `let` → `var` fix it
//! promised.

use ldh_diag::Diagnostic;

/// What `ldh check` reports: the syntax errors, or, with none, the
/// checker's.
fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    if !parse.errors().is_empty() {
        return parse.errors().to_vec();
    }
    ldh_check::check(&[parse]).diagnostics
}

/// The one diagnostic of `code` in `src`'s report.
#[track_caller]
fn one(src: &str, code: &str) -> Diagnostic {
    let ds = reported(src);
    let of: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(of.len(), 1, "want one {code}:\n{ds:#?}\n{src}");
    of[0].clone()
}

/// `src` with `edits` applied, last first.
fn applied(src: &str, edits: &[ldh_diag::Edit]) -> String {
    let mut edits = edits.to_vec();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn codes(src: &str) -> Vec<String> {
    reported(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// D-LOOP-UNBOUNDED: the remedy is the loop's own head with a bound.

#[test]
fn an_unbounded_while_is_told_to_bound_its_own_head() {
    let src = "proc f() {\n  var i: u8 = 0\n  while i < 9 { i += 1 }\n}\nscene Main { f() }\n";
    let d = one(src, "D-LOOP-UNBOUNDED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("bound it: while i < 9 max N { … }, N the most passes it may make")
    );
}

#[test]
fn an_unbounded_loop_is_told_to_write_while_true_with_a_bound() {
    let src = "proc g() {\n  loop { }\n}\nscene Main { g() }\n";
    let d = one(src, "D-LOOP-UNBOUNDED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("bound it: while true max N { … }, N the most passes it may make")
    );
}

#[test]
fn a_while_head_over_lines_is_given_on_one() {
    let src = "proc f() {\n  var i: u8 = 0\n  while i < 9 &&\n      i != 4 { i += 1 }\n}\nscene Main { f() }\n";
    let d = one(src, "D-LOOP-UNBOUNDED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("bound it: while i < 9 && i != 4 max N { … }, N the most passes it may make")
    );
}

#[test]
fn the_remedy_followed_checks_clean() {
    let src = "proc f() {\n  var i: u8 = 0\n  while i < 9 max 9 { i += 1 }\n}\nproc g() {\n  while true max 4 { }\n}\nscene Main {\n  f()\n  g()\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

// D-UNKNOWN-NAME: nearest names of the position's kind only.

#[test]
fn a_type_position_offers_types_not_values() {
    let src = "var s: u8 = 0\nvar x: u9 = 0\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "u9 is not declared; nearest: u8");
}

#[test]
fn a_type_position_offers_declared_types() {
    let src =
        "record Stats { hp: u8 }\nvar stat: u8 = 0\nvar s: Stat = Stats(hp: 1)\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Stat is not declared; nearest: Stats");
}

#[test]
fn a_value_position_offers_values_not_types() {
    let src = "enum Mood { calm }\nvar mode: u8 = 0\nscene Main {\n  mode = Moode\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Moode is not declared; nearest: mode");
}

#[test]
fn a_qualifier_still_offers_a_type() {
    let src = "enum Mood { calm }\nvar mode: u8 = 0\nvar m: Mood = Moode.calm\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Moode is not declared; nearest: Mood");
}

#[test]
fn a_callee_offers_callables_not_values() {
    let src = "var jumps: u8 = 0\nproc jump() { }\nscene Main {\n  jumpp()\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "jumpp is not declared; nearest: jump");
}

#[test]
fn a_goto_offers_scenes_only() {
    let src = "var Plu: u8 = 0\nscene Play { }\nscene Main {\n  goto Ply\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Ply is not declared; nearest: Play");
}

#[test]
fn a_spawned_kind_offers_kinds_only() {
    let src = "var Bal: u8 = 0\nactor Ball 8x8 { }\nscene Main {\n  spawn Bll\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Bll is not declared; nearest: Ball");
}

#[test]
fn a_conformance_offers_protocols_only() {
    let src = "var Hurts: u8 = 0\nprotocol Hurt { hp: u8 }\nactor A: Hurtz 8x8 { hp: u8 = 0 }\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Hurtz is not declared; nearest: Hurt");
}

// D-UNKNOWN-NAME: the slips other languages teach.

#[test]
fn null_nil_and_none_capitalized_are_fixed_to_none() {
    for word in ["null", "nil", "None"] {
        let src = format!("actor Ball 8x8 {{ }}\nvar b: Ball? = {word}\nscene Main {{ }}\n");
        let d = one(&src, "D-UNKNOWN-NAME");
        assert_eq!(d.message, format!("{word} is not declared"), "{word}");
        assert_eq!(d.remedy.as_deref(), Some("write none"), "{word}");
        let fixed = applied(&src, &d.fixes);
        assert_eq!(fixed, src.replace(word, "none"));
        assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
    }
}

#[test]
fn capitalized_booleans_are_fixed_to_lowercase() {
    for (word, right) in [("True", "true"), ("False", "false")] {
        let src = format!("var w: bool = {word}\nscene Main {{ }}\n");
        let d = one(&src, "D-UNKNOWN-NAME");
        assert_eq!(d.message, format!("{word} is not declared"));
        assert_eq!(d.remedy, Some(format!("write {right}")));
        let fixed = applied(&src, &d.fixes);
        assert_eq!(fixed, src.replace(word, right));
        assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
    }
}

#[test]
fn a_slip_in_a_body_is_fixed_too() {
    let src = "var w: bool = true\nscene Main {\n  w = False\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(applied(src, &d.fixes), src.replace("False", "false"));
}

#[test]
fn string_is_a_suggestion_of_text_not_a_fix() {
    let src = "var s: string = \"hi\"\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "string is not declared");
    assert_eq!(d.remedy.as_deref(), Some("write text"));
    assert!(d.fixes.is_empty(), "{d:#?}");
    let after = applied(src, &d.suggestions);
    assert_eq!(after, src.replace("string", "text"));
}

#[test]
fn int_is_explained() {
    let src = "var s: u8 = 0\nvar t: int = 0\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(
        d.message,
        "LoadHigh has no int; integers are u8, i8, u16 and i16"
    );
    assert_eq!(d.remedy.as_deref(), Some("write u8, i8, u16 or i16"));
    assert!(d.fixes.is_empty() && d.suggestions.is_empty(), "{d:#?}");
}

#[test]
fn a_declared_slip_word_is_an_ordinary_name() {
    let src = "var nil: u8 = 0\nvar int: u8 = 0\nscene Main {\n  nil = int\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

#[test]
fn a_slip_word_as_a_member_is_no_slip() {
    let src = "enum Mood { calm }\nvar m: Mood = Mood.None\nscene Main { }\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert!(d.fixes.is_empty(), "{d:#?}");
}

// A wait form written without `await`.

/// A test cannot wait (D-TEST-WAITS), so the fix is withheld and the
/// remedy names the move (rv252 F1); a scene's `say` keeps its fix.
#[test]
fn a_wait_form_without_await_in_a_test_names_the_move_and_offers_no_fix() {
    let src =
        "scene Main {\n  say \"hi\"\n}\nstart Main\ntest T \"x\" in Main {\n  say \"hi\"\n}\n";
    let ds: Vec<_> = reported(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-WAIT-WITHOUT-AWAIT")
        .collect();
    assert_eq!(ds.len(), 2, "{ds:#?}");
    assert_eq!(ds[0].primary.line, 2);
    assert_eq!(ds[0].fixes.len(), 1, "{ds:#?}");
    assert_eq!(ds[1].primary.line, 6);
    assert!(ds[1].fixes.is_empty(), "{ds:#?}");
    assert_eq!(
        ds[1].remedy.as_deref(),
        Some(
            "move the say into the game's scripts; a test's statements run between ticks and cannot wait"
        )
    );
}

#[test]
fn say_without_await_is_a_wait_form_with_the_await_fix() {
    let src = "scene Main {\n  say \"hi\"\n}\n";
    let d = one(src, "D-WAIT-WITHOUT-AWAIT");
    assert_eq!(d.message, "say waits, so it is written with await");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write await before say (ldh fix inserts it)")
    );
    assert_eq!((d.primary.line, d.primary.col), (2, 3));
    let fixed = applied(src, &d.fixes);
    assert_eq!(fixed, "scene Main {\n  await say \"hi\"\n}\n");
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
fn each_wait_form_at_a_statements_head_is_reported_once() {
    let cases = [
        ("say \"hi\"", "say"),
        ("menu [\"a\", \"b\"]", "menu"),
        ("fade out 8", "fade"),
        ("fade in 8", "fade"),
        ("dialog \"hi\"", "dialog"),
    ];
    for (stmt, form) in cases {
        let src = format!("scene Main {{\n  {stmt}\n}}\n");
        let ds = reported(&src);
        assert_eq!(ds.len(), 1, "{stmt}: {ds:#?}");
        assert_eq!(ds[0].code.name(), "D-WAIT-WITHOUT-AWAIT", "{stmt}");
        assert_eq!(
            ds[0].message,
            format!("{form} waits, so it is written with await")
        );
        let fixed = applied(&src, &ds[0].fixes);
        assert_eq!(fixed, format!("scene Main {{\n  await {stmt}\n}}\n"));
    }
}

#[test]
fn a_menu_as_a_whole_right_hand_side_takes_await_too() {
    let src = "scene Main {\n  let c = menu [\"a\", \"b\"]\n}\n";
    let d = one(src, "D-WAIT-WITHOUT-AWAIT");
    let fixed = applied(src, &d.fixes);
    assert_eq!(
        fixed,
        "scene Main {\n  let c = await menu [\"a\", \"b\"]\n}\n"
    );
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
fn a_wait_form_in_a_proc_is_reported_and_the_rest_parses() {
    let src = "proc p() {\n  menu [\"a\", \"b\"]\n  say \"x\"\n}\nscene Main { p() }\n";
    let ds = reported(src);
    let names: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert_eq!(
        names,
        ["D-WAIT-WITHOUT-AWAIT", "D-WAIT-WITHOUT-AWAIT"],
        "{ds:#?}"
    );
}

#[test]
fn the_checker_runs_on_a_tree_with_a_wait_form_missing_its_await() {
    // The checker still runs on a tree with syntax errors (the CLI shows
    // only those); it must not panic on an await node with no `await`.
    let src = "proc p() {\n  say \"x\"\n}\ntask t() {\n  let c = menu [\"a\"]\n  fade out 8\n}\nscene Main {\n  p()\n  await t()\n  race { say \"a\" } with { wait 2 } finally { say \"b\" }\n}\n";
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(!parse.errors().is_empty());
    let _ = ldh_check::check(&[parse]);
}

#[test]
fn the_words_used_as_names_stay_reserved_or_ordinary() {
    // `say` and `menu` are reserved: as a declared name each is still
    // D-RESERVED-NAME. `fade` and `dialog` are contextual: a variable or
    // a proc so named stays an ordinary name.
    let d = one("proc say() { }\nscene Main { }\n", "D-RESERVED-NAME");
    assert!(d.message.contains("`say`"), "{d:#?}");
    let d = one("var menu: u8 = 0\nscene Main { }\n", "D-RESERVED-NAME");
    assert!(d.message.contains("`menu`"), "{d:#?}");
    let src = "var fade: u8 = 0\nvar dialog: u8 = 0\nproc f(n: u8) { }\nscene Main {\n  fade = 3\n  dialog += 1\n  f(fade)\n}\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

// D-LET-REASSIGNED: the fix it promised.

#[test]
fn a_reassigned_let_is_fixed_to_var_at_its_declaration() {
    let src = "scene Main {\n  let x: u8 = 1\n  x = 2\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it with var at :2: var x: u8 = 1")
    );
    let fixed = applied(src, &d.fixes);
    assert_eq!(fixed, "scene Main {\n  var x: u8 = 1\n  x = 2\n}\n");
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
fn a_field_of_a_let_record_is_fixed_at_the_let() {
    let src = "record R { hp: u8 }\nscene Main {\n  let r = R(hp: 1)\n  r.hp = 2\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    let fixed = applied(src, &d.fixes);
    assert_eq!(fixed, src.replacen("let r", "var r", 1));
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
fn a_compound_assignment_of_a_let_is_fixed_too() {
    let src = "scene Main {\n  let n: u8 = 1\n  n += 2\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    assert_eq!(applied(src, &d.fixes), src.replacen("let n", "var n", 1));
}

#[test]
fn a_top_level_let_is_fixed_at_its_declaration() {
    let src = "let TOP: u8 = 3\nscene Main {\n  TOP = 4\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it with var at :1: var TOP: u8 = 3")
    );
    let fixed = applied(src, &d.fixes);
    assert_eq!(fixed, src.replacen("let TOP", "var TOP", 1));
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
fn a_long_declaration_is_shown_by_its_first_line() {
    let src = "record R { hp: u8, mp: u8 }\nscene Main {\n  let r = R(\n    hp: 1,\n    mp: 2)\n  r.hp = 2\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it with var at :3: var r = R( …")
    );
    assert_eq!(d.fixes.len(), 1);
}

#[test]
fn bindings_no_let_statement_declares_have_no_fix() {
    // A loop binder, a destructured name (var takes one name) and a name
    // an `if let` unwrapped: no `let` to turn into `var`.
    let cases = [
        "proc f() {\n  for i in 0..3 { i = 1 }\n}\nscene Main { f() }\n",
        "proc f() {\n  let (a, b) = (1, 2)\n  a = 3\n}\nscene Main { f() }\n",
        "actor Ball 8x8 { }\nscene Main {\n  var q: Ball? = none\n  if let q { q = none }\n}\n",
    ];
    for src in cases {
        let d = one(src, "D-LET-REASSIGNED");
        assert!(d.fixes.is_empty(), "{src}\n{d:#?}");
        assert!(d.suggestions.is_empty(), "{src}\n{d:#?}");
    }
}
