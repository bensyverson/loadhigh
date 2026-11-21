//! The diagnostics audit's rewordings (project/2026-11-20-diagnostics-
//! audit.md ▸ Part 1, Wording = reword; rulings ▸ Hundred-twenty-first
//! round 8 with its amendments; leaf `KBAUT9`), as the checker emits them.
//! A code nothing emits yet moves in the catalog and 08 alone, which
//! crates/ldh-diag's catalog_matches_08 ties.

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

/// The remedy of the one diagnostic of `code` in `src`'s report.
#[track_caller]
fn remedy(src: &str, code: &str) -> String {
    let ds = reported(src);
    let of: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(of.len(), 1, "want one {code}:\n{ds:#?}\n{src}");
    of[0].remedy.clone().unwrap_or_default()
}

// Spellings: each remedy says what to type.

#[test]
fn a_logic_word_is_told_what_to_write() {
    let src = "var a: bool = true\nvar b: bool = true\nscene Main {\n  if a and b { }\n}\n";
    assert_eq!(
        remedy(src, "D-LOGIC-SPELLING"),
        "write && (ldh fix rewrites it)"
    );
}

#[test]
fn sram_in_a_test_is_told_to_write_sav() {
    let src = "scene Title {\n}\ntest t \"loads\" in Title {\n  sram \"one.sav\"\n}\n";
    assert_eq!(
        remedy(src, "D-SAV-SPELLING"),
        "write sav (ldh fix rewrites it)"
    );
}

#[test]
fn a_python_conditional_is_told_what_to_write() {
    let src = "var c: bool = true\nscene Main {\n  let y: u8 = 1 if c else 2\n}\n";
    assert_eq!(
        remedy(src, "D-COND-SPELLING"),
        "write if c { a } else { b } (ldh fix rewrites it)"
    );
}

#[test]
fn an_else_on_its_own_line_is_told_what_to_write() {
    let src = "var c: bool = true\nscene Main {\n  if c { }\n  else { }\n}\n";
    assert_eq!(
        remedy(src, "D-ELSE-ON-NEW-LINE"),
        "write } else { on one line (ldh fix joins them)"
    );
}

#[test]
fn an_else_that_cannot_be_joined_promises_no_fix() {
    // A comment between the `}` and the `else` would be swallowed by the
    // join, so there is no fix, and the remedy does not claim one.
    let src = "var c: bool = true\nscene Main {\n  if c { }\n  // why\n  else { }\n}\n";
    let ds = reported(src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-ELSE-ON-NEW-LINE")
        .expect("D-ELSE-ON-NEW-LINE");
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert_eq!(d.remedy.as_deref(), Some("write } else { on one line"));
}

#[test]
fn a_label_written_with_equals_is_told_what_to_write() {
    let src = "proc f(n: u8) { }\nscene Main {\n  f(n = 1)\n}\n";
    assert_eq!(
        remedy(src, "D-LABEL-SPELLING"),
        "write n: … (ldh fix rewrites it)"
    );
}

// Names: the rename codes name the collision and invent no name.

#[test]
fn a_local_shadowing_a_field_names_the_field() {
    let src = "actor A 8x8 {\n  cpu: u8 = 0\n  on press a {\n    let cpu = 1\n    hp = cpu\n  }\n  hp: u8 = 0\n}\nscene Main { spawn A }\n";
    assert_eq!(
        remedy(src, "D-SHADOWS-FIELD"),
        "this local hides field cpu; give it its own name"
    );
}

#[test]
fn a_local_hiding_a_parameter_names_it() {
    let src = "proc f(n: u8) {\n  let n = 2\n}\nscene Main { f(1) }\n";
    assert_eq!(
        remedy(src, "D-SHADOWS-LOCAL"),
        "this local hides the parameter n; give it its own name, since a name means one thing in one body"
    );
}

#[test]
fn a_declaration_shadowing_a_built_in_names_it() {
    let src = "scene Main {\n  let ticks = 0\n}\n";
    assert_eq!(
        remedy(src, "D-SHADOWS-BUILTIN"),
        "this hides the built-in ticks; give it its own name"
    );
}

#[test]
fn a_keyword_written_as_a_name_is_told_to_give_it_its_own() {
    let src = "scene Main {\n  var hold: u8 = 0\n}\ntest t \"x\" in Main {\n  hold = 2\n}\n";
    assert_eq!(
        remedy(src, "D-KEYWORD-AS-NAME"),
        "give the variable its own name"
    );
}

// Maps, budgets and assets.

#[test]
fn an_unknown_raster_target_lists_the_targets_to_write() {
    let src = "raster road scroll.z {\n  lines 0..144: 0\n}\nscene Main { }\n";
    assert_eq!(
        remedy(src, "D-RASTER-TARGET"),
        "write scroll.x, scroll.y or show"
    );
}

#[test]
fn an_sram_size_names_each_size_to_write() {
    let src = "game G { target: dmg, edition: 1, sram: 8000 }\nscene Main { }\n";
    assert_eq!(
        remedy(src, "D-SRAM-SIZE"),
        "write sram: 8192 (8 KiB) or sram: 32768 (32 KiB)"
    );
}

#[test]
fn an_animation_with_no_every_is_given_a_rate() {
    let src = "sprite runner 16x16 (a, b) {\n  go: [b, a]\n}\nscene Main { }\n";
    let ds = reported(src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-ANIM-NO-EVERY")
        .unwrap_or_else(|| panic!("{ds:#?}"));
    assert_eq!(
        d.remedy.as_deref(),
        Some("give it a rate: go: [b, a] every 8, the ticks each frame shows")
    );
}

/// The one diagnostic of `code` in `src`'s report.
#[track_caller]
fn one(src: &str, code: &str) -> Diagnostic {
    let ds = reported(src);
    let of: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(of.len(), 1, "want one {code}:\n{ds:#?}\n{src}");
    of[0].clone()
}

// Waiting, effects and callables.

#[test]
fn a_proc_that_waits_itself_names_the_wait() {
    let src =
        "proc hurt() {\n  wait 3\n}\ntask t() {\n  hurt()\n  wait 1\n}\nscene Main { await t() }\n";
    let d = one(src, "D-PROC-WAITS");
    assert_eq!(
        d.message,
        "proc hurt waits at :2 (wait 3); a proc finishes within one tick"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it task, and call it with await: await hurt()")
    );
}

#[test]
fn a_proc_that_waits_through_a_call_names_the_call() {
    let src = "task step() {\n  wait 1\n}\nproc hurt() {\n  let n: u8 = 1\n  await step()\n}\ntask t() {\n  hurt()\n  wait 1\n}\nscene Main { await t() }\n";
    let d = one(src, "D-PROC-WAITS");
    assert_eq!(d.message, "proc hurt waits at :6 through its call of step");
}

/// A `fn` cannot wait either (03 ▸ Callables), so it takes 08's wordings
/// for a fn; the proc's own wording would call it a proc (leaf fQNYYl).
#[test]
fn a_fn_that_waits_itself_names_the_wait() {
    let src = "fn f() -> u8 {\n  wait 1\n  return 1\n}\n";
    let d = one(src, "D-PROC-WAITS");
    assert_eq!(d.message, "fn f waits at :2 (wait 1); a fn cannot wait");
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it task, and call it with await: await f()")
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

#[test]
fn a_fn_that_waits_through_a_call_names_the_call() {
    let src = "fn a() -> u8 {\n  wait 1\n  return 1\n}\nfn b() -> u8 {\n  return a()\n}\n";
    let ds = reported(src);
    let b: Vec<&Diagnostic> = ds
        .iter()
        .filter(|d| d.code.name() == "D-PROC-WAITS" && d.message.starts_with("fn b"))
        .collect();
    assert_eq!(b.len(), 1, "{ds:#?}");
    assert_eq!(b[0].message, "fn b waits at :6 through its call of a");
}

#[test]
fn a_loop_without_a_wait_names_where_its_body_ends() {
    let src = "var lead: bool = false\nscene Play {\n  loop {\n    if lead { yield }\n  }\n}\n";
    let d = one(src, "D-LOOP-WITHOUT-WAIT");
    assert_eq!(
        d.remedy.as_deref(),
        Some("add yield at the end of the loop's body (:5), wait until …, or bound it with max N")
    );
}

#[test]
fn a_callable_that_calls_itself_directly_names_the_line() {
    let src = "proc walk(n: u8) {\n  if n > 0 {\n    walk(n - 1)\n  }\n}\nscene Main { walk(3) }\n";
    let d = one(src, "D-RECURSION");
    assert_eq!(d.message, "proc walk calls itself at :3");
}

#[test]
fn a_cycle_through_another_callable_keeps_via() {
    let src = "proc a() { b() }\nproc b() { a() }\nscene Main { a() }\n";
    let ds = reported(src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-RECURSION")
        .unwrap_or_else(|| panic!("{ds:#?}"));
    assert!(d.message.contains(" via "), "{}", d.message);
}

#[test]
fn an_event_cycle_says_how_to_break_it() {
    let src = "var n: u8 = 0\nscene S {\n  on ping {\n    n += 1\n    emit ping\n  }\n  on press a { emit ping }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        remedy(src, "D-EVENT-CYCLE"),
        "emit ping somewhere a handler on ping cannot reach, or set a field and emit it in the next tick"
    );
}

#[test]
fn an_emit_mismatch_shows_the_declaration() {
    let src = "event Scored(n: u8)\nscene S {\n  on press a { emit Scored(1, 2) }\n}\n";
    assert_eq!(
        remedy(src, "D-EMIT-MISMATCH"),
        "pass what event Scored declares, in its order: Scored(n: u8)"
    );
    let src = "event Scored(n: u8)\nscene S {\n  on press a { emit Scored(true) }\n}\n";
    assert_eq!(
        remedy(src, "D-EMIT-MISMATCH"),
        "pass what event Scored declares, in its order: Scored(n: u8)"
    );
}

// Numbers and types.

#[test]
fn a_literal_out_of_range_names_the_place_and_the_largest_value() {
    let src = "scene Main {\n  var hp: u8 = 0\n  hp = 300\n}\n";
    assert_eq!(
        remedy(src, "D-LITERAL-RANGE"),
        "use u16 for hp, or write a value up to 255"
    );
}

#[test]
fn a_fixed_literal_out_of_range_names_the_place_and_the_largest_value() {
    let src = "scene Main {\n  var v: fx = 0.0\n  v = 144.0\n}\n";
    assert_eq!(
        remedy(src, "D-LITERAL-RANGE"),
        "use px for v, or write a value from -128 to 127.996"
    );
}

#[test]
fn a_type_mismatch_an_as_converts_prints_the_as() {
    let src = "var alive: bool = true\nscene Main {\n  var hp: u8 = 0\n  hp = alive\n}\n";
    let d = one(src, "D-TYPE-MISMATCH");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write alive as u8, or change the declaration")
    );
    let src =
        "enum Mood { calm }\nvar m: Mood = .calm\nscene Main {\n  var hp: u8 = 0\n  hp = m\n}\n";
    let d = one(src, "D-TYPE-MISMATCH");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write m as u8, or change the declaration")
    );
}

// Calls.

#[test]
fn too_many_arguments_name_the_signature() {
    let src = "proc g(a: u8, b: u8) { }\nscene Main {\n  g(1, 2, 3)\n}\n";
    assert_eq!(
        remedy(src, "D-ARG-COUNT"),
        "g takes (a: u8, b: u8): drop the extra argument"
    );
}

#[test]
fn too_few_arguments_name_what_to_pass() {
    let src = "proc g(a: u8, b: u8) { }\nscene Main {\n  g(1)\n}\n";
    assert_eq!(remedy(src, "D-ARG-COUNT"), "pass b: u8");
}
