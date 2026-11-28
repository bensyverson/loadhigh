//! The diagnostics audit's default fixes, which keep the program's meaning
//! (rulings ▸ Hundred-twenty-first round 8; the audit's proposed leaf 3):
//! each run through `ldh fix` with no `--all`, and the fixed game checks
//! clean.

use ldh_diag::Code;

use crate::support::{fixed_clean, fixes_of, vars};

// ---- D-SYNTAX's slips ------------------------------------------------------

#[test]
fn elif_becomes_else_if() {
    let src = "var x: u8 = 0\nproc f() {\n  if x == 1 {\n    x = 2\n  } elif x == 2 {\n    x = 3\n  }\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("elif", "else if"));
}

#[test]
fn plus_plus_becomes_plus_equals_one() {
    let src = "var x: u8 = 0\nproc f() {\n  x++\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, "var x: u8 = 0\nproc f() {\n  x += 1\n}\n");
}

#[test]
fn minus_minus_becomes_minus_equals_one() {
    let src = "var x: u8 = 1\nproc f() {\n  x--\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, "var x: u8 = 1\nproc f() {\n  x -= 1\n}\n");
}

#[test]
fn an_assignment_in_an_if_condition_becomes_a_compare() {
    let src = "var x: u8 = 0\nproc f() {\n  if x = 1 {\n    x = 2\n  }\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("if x = 1", "if x == 1"));
}

#[test]
fn an_assignment_in_a_while_condition_becomes_a_compare() {
    let src = "var x: u8 = 0\ntask f() {\n  while x = 1 {\n    wait 1\n  }\n}\nscene Play { await f() }\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("while x = 1", "while x == 1"));
}

#[test]
fn a_compare_in_a_let_becomes_a_binding() {
    let src = "var x: u8 = 0\nproc f() {\n  let y == 1\n  x = y\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("let y == 1", "let y = 1"));
}

#[test]
fn a_compare_in_a_var_becomes_a_binding() {
    let src = "var x: u8 = 0\nproc f() {\n  var y: u8 == 1\n  y += 1\n  x = y\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("var y: u8 == 1", "var y: u8 = 1"));
}

#[test]
fn triple_equals_becomes_double() {
    let src = "var x: u8 = 0\nproc f() {\n  if x === 1 {\n    x = 2\n  }\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("===", "=="));
}

#[test]
fn bang_double_equals_becomes_not_equal() {
    let src = "var x: u8 = 0\nproc f() {\n  if x !== 1 {\n    x = 2\n  }\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(fixed, src.replace("!==", "!="));
}

#[test]
fn every_slip_in_a_file_is_fixed_in_one_run() {
    let src = "var x: u8 = 0\nproc f() {\n  x++\n  if x === 1 {\n    x--\n  }\n}\n";
    let fixed = fixed_clean(Code::Syntax, src);
    assert_eq!(
        fixed,
        "var x: u8 = 0\nproc f() {\n  x += 1\n  if x == 1 {\n    x -= 1\n  }\n}\n"
    );
}

#[test]
fn an_unknown_slip_takes_no_fix() {
    assert_eq!(fixes_of(Code::Syntax, "proc f() {\n  x = = 1\n}\n"), 0);
}

// ---- D-STATEMENT-IN-ARM ---------------------------------------------------

#[test]
fn a_statement_arm_is_wrapped_in_braces() {
    let src = "enum Look { bare, wide }\nproc show(l: Look) {\n  match l { .bare => return, .wide => { } }\n}\n";
    let fixed = fixed_clean(Code::StatementInArm, src);
    assert_eq!(fixed, src.replace("=> return,", "=> { return },"));
}

#[test]
fn a_statement_arm_with_operands_is_wrapped_whole() {
    let src = "enum Look { bare, wide }
task show(l: Look) {
  match l {
    .bare => wait (1 + 2)
    .wide => { wait 2 }
  }
}
scene Play { await show(.bare) }
";
    let fixed = fixed_clean(Code::StatementInArm, src);
    assert_eq!(fixed, src.replace("=> wait (1 + 2)", "=> { wait (1 + 2) }"));
}

// ---- D-UNION-EQUALITY -------------------------------------------------------

const ACT: &str = "union Act { Idle, Move(by: i8) }\nvar n: u8 = 0\n";

#[test]
fn equality_with_a_bare_variant_becomes_is() {
    let src = format!("{ACT}proc step(a: Act) {{\n  if a == .Idle {{\n    n = 1\n  }}\n}}\n");
    let fixed = fixed_clean(Code::UnionEquality, &src);
    assert_eq!(fixed, src.replace("a == .Idle", "a is .Idle"));
}

#[test]
fn inequality_becomes_a_negated_is() {
    let src = format!("{ACT}proc step(a: Act) {{\n  if a != .Idle {{\n    n = 1\n  }}\n}}\n");
    let fixed = fixed_clean(Code::UnionEquality, &src);
    assert_eq!(fixed, src.replace("a != .Idle", "!(a is .Idle)"));
}

#[test]
fn a_qualified_variant_becomes_is_too() {
    let src = format!("{ACT}proc step(a: Act) {{\n  if a == Act.Idle {{\n    n = 1\n  }}\n}}\n");
    let fixed = fixed_clean(Code::UnionEquality, &src);
    assert_eq!(fixed, src.replace("a == Act.Idle", "a is .Idle"));
}

#[test]
fn a_variant_with_a_payload_is_left_to_the_author() {
    let src =
        format!("{ACT}proc step(a: Act) {{\n  if a == .Move(by: 1) {{\n    n = 1\n  }}\n}}\n");
    assert_eq!(fixes_of(Code::UnionEquality, &src), 0);
}

// ---- D-ARG-ORDER ------------------------------------------------------------

#[test]
fn a_positional_after_a_label_takes_its_positions_label() {
    let src = "var s: u8 = 0\nproc g(a: u8, b: u8) { s = a + b }\nproc go() {\n  g(a: 1, 2)\n}\n";
    let fixed = fixed_clean(Code::ArgOrder, src);
    assert_eq!(fixed, src.replace("g(a: 1, 2)", "g(a: 1, b: 2)"));
}

#[test]
fn every_positional_after_a_label_is_labeled_in_one_fix() {
    let src = "var s: u8 = 0\nproc g(a: u8, b: u8, c: u8) { s = a + b + c }\nproc go() {\n  g(a: 1, 2, 3)\n}\n";
    let fixed = fixed_clean(Code::ArgOrder, src);
    assert_eq!(fixed, src.replace("g(a: 1, 2, 3)", "g(a: 1, b: 2, c: 3)"));
}

#[test]
fn an_events_arguments_are_labeled_alike() {
    let src = "var s: u8 = 0\nevent bump(by: u8, n: u8)\nscene Play {\n  on bump(by, n) { s = by + n }\n  emit bump(by: 1, 2)\n  loop { yield }\n}\n";
    let fixed = fixed_clean(Code::ArgOrder, src);
    assert_eq!(
        fixed,
        src.replace("emit bump(by: 1, 2)", "emit bump(by: 1, n: 2)")
    );
}

#[test]
fn a_payloads_arguments_are_labeled_alike() {
    let src = "union Act { Idle, Move(dx: i8, dy: i8) }\nproc go() {\n  let a = Act.Move(dx: 1, 2)\n  if a is .Idle { }\n}\n";
    let fixed = fixed_clean(Code::ArgOrder, src);
    assert_eq!(
        fixed,
        src.replace("Act.Move(dx: 1, 2)", "Act.Move(dx: 1, dy: 2)")
    );
}

#[test]
fn a_positional_whose_position_is_labeled_is_left_to_the_author() {
    // `4` stands where `pace` is, which `pace: 2` binds: `x` was meant,
    // but which parameter is a guess.
    let src = "var speed: u8 = 0\nproc move_to(x: u8, pace: u8 = 1) { speed = x + pace }\n\nproc go() {\n  move_to(pace: 2, 4)\n}\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    assert!(r.applied.is_empty() && r.skipped.is_empty(), "{r:?}");
}

#[test]
fn a_positional_past_an_unbound_parameter_is_left_to_the_author() {
    // `3` stands where `c` is, but `b`, left to its default, may be meant.
    let src = "var s: u8 = 0\nproc g(a: u8, b: u8 = 0, c: u8 = 0) { s = a + b + c }\nproc go() {\n  g(a: 1, c: 2, 3)\n}\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    assert!(r.applied.is_empty(), "{r:?}");
}

// ---- D-PROC-WAITS and D-VARIABLE-FONT-NO-WAIT --------------------------------

#[test]
fn a_waiting_proc_becomes_a_task_awaited_at_each_call() {
    let src = "proc hurt() { wait 3 }\nscene Play { hurt() }\n";
    let fixed = fixed_clean(Code::ProcWaits, src);
    assert_eq!(
        fixed,
        "task hurt() { wait 3 }\nscene Play { await hurt() }\n"
    );
}

#[test]
fn a_proc_waiting_through_a_task_is_awaited_from_a_handler_and_a_task_too() {
    let src = "\
var n: u8 = 0
task pause() { wait 1 }
proc hurt() {
  await pause()
}
task t() {
  hurt()
  wait 1
}
scene Play {
  on press a { hurt() }
  await t()
}
";
    let fixed = fixed_clean(Code::ProcWaits, src);
    assert_eq!(
        fixed,
        src.replace("proc hurt", "task hurt")
            .replace("  hurt()\n", "  await hurt()\n")
            .replace("{ hurt() }", "{ await hurt() }")
    );
}

#[test]
fn a_proc_whose_result_is_bound_is_awaited_on_the_right() {
    let src = "var n: u8 = 0\nproc roll() -> u8 {\n  wait 1\n  return 4\n}\nscene Play {\n  let r = roll()\n  n = r\n}\n";
    let fixed = fixed_clean(Code::ProcWaits, src);
    assert_eq!(
        fixed,
        src.replace("proc roll", "task roll")
            .replace("= roll()", "= await roll()")
    );
}

#[test]
fn a_proc_called_inside_an_expression_is_left_to_the_author() {
    let src = "var n: u8 = 0\nproc roll() -> u8 {\n  wait 1\n  return 4\n}\nscene Play {\n  n = roll() + 1\n}\n";
    assert_eq!(fixes_of(Code::ProcWaits, src), 0);
}

#[test]
fn a_proc_called_from_a_proc_is_left_to_the_author() {
    let src = "proc hurt() { wait 3 }\nproc go() { hurt() }\nscene Play {\n  go()\n  wait 1\n}\n";
    assert_eq!(fixes_of(Code::ProcWaits, src), 0);
}

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\n";

#[test]
fn a_proc_drawing_in_a_variable_font_becomes_a_task() {
    let src = format!(
        "{FONT}proc show_end() {{\n  text \"Game over\" at (0, 0) font talk\n}}\nscene Play {{\n  show_end()\n}}\n"
    );
    let fixed = fixed_clean(Code::VariableFontNoWait, &src);
    assert_eq!(
        fixed,
        src.replace("proc show_end", "task show_end")
            .replace("  show_end()", "  await show_end()")
    );
}

#[test]
fn text_in_a_variable_font_in_a_finally_is_left_to_the_author() {
    let src = format!(
        "{FONT}scene Play {{\n  race {{ wait 1 }} with {{ wait 2 }} finally {{\n    text \"x\" at (0, 0) font talk\n  }}\n}}\n"
    );
    assert_eq!(fixes_of(Code::VariableFontNoWait, &src), 0);
}

// ---- D-LOOP-UNBOUNDED -------------------------------------------------------

#[test]
fn a_counted_loop_takes_the_count_it_reaches_as_its_bound() {
    let src = "var slots: u8[8] = [0, 0, 3, 0, 5, 0, 0, 1]\nfn first_empty() -> u8 {\n  var i: u8 = 0\n  while i < 8 && slots[i] != 0 { i += 1 }\n  return i\n}\n";
    let fixed = fixed_clean(Code::LoopUnbounded, src);
    assert_eq!(
        fixed,
        src.replace("slots[i] != 0 {", "slots[i] != 0 max 8 {")
    );
}

#[test]
fn a_loop_by_twos_from_one_takes_its_own_count() {
    let src = "var s: u8 = 0\nproc sum() {\n  var i: u8 = 1\n  s = 0\n  while i < 10 {\n    s += i\n    i += 2\n  }\n}\n";
    let fixed = fixed_clean(Code::LoopUnbounded, src);
    assert_eq!(fixed, src.replace("while i < 10 {", "while i < 10 max 5 {"));
}

#[test]
fn a_loop_counting_down_takes_its_count() {
    let src = "var s: u8 = 0\nproc down() {\n  var i: u8 = 6\n  while i > 0 {\n    i -= 1\n    s += 1\n  }\n}\n";
    let fixed = fixed_clean(Code::LoopUnbounded, src);
    assert_eq!(fixed, src.replace("while i > 0 {", "while i > 0 max 6 {"));
}

#[test]
fn a_loop_that_writes_its_counter_elsewhere_is_left_to_the_author() {
    let src = "var s: u8 = 0\nproc sum() {\n  var i: u8 = 0\n  while i < 8 {\n    if s > 3 { i = 0 }\n    i += 1\n  }\n}\n";
    assert_eq!(fixes_of(Code::LoopUnbounded, src), 0);
}

#[test]
fn a_loop_that_may_skip_its_step_is_left_to_the_author() {
    let src = "var s: u8 = 0\nproc sum() {\n  var i: u8 = 0\n  while i < 8 {\n    if s > 3 { continue }\n    i += 1\n  }\n}\n";
    assert_eq!(fixes_of(Code::LoopUnbounded, src), 0);
}

#[test]
fn a_loop_whose_last_step_overflows_is_left_to_the_author() {
    let src =
        "var s: u8 = 0\nproc sum() {\n  var i: u8 = 0\n  while i < 255 {\n    i += 2\n  }\n}\n";
    assert_eq!(fixes_of(Code::LoopUnbounded, src), 0);
}

#[test]
fn an_uncounted_loop_is_left_to_the_author() {
    let src =
        "var s: u8 = 0\nproc spin() {\n  loop {\n    s += 1\n    if s > 9 { break }\n  }\n}\n";
    assert_eq!(fixes_of(Code::LoopUnbounded, src), 0);
}

// ---- D-PALETTE-NAME ---------------------------------------------------------

const RED: &str = "\
palette Red (white, lightgray, darkgray, black)
sprite s 8x8 (a, b)
actor Ball 8x8 sprite s {
  loop {
    pal = Red
    yield
  }
}
scene Play {
  bg.pal = Red
  spawn Ball()
  wait 1
}
";

#[test]
fn a_capitalized_palette_is_lowercased_at_its_declaration_and_each_use() {
    let fixed = fixed_clean(Code::PaletteName, RED);
    assert_eq!(fixed, RED.replace("Red", "red"));
}

#[test]
fn a_palette_named_dmg_is_reported_with_no_fix() {
    let src = "palette dmg (white, lightgray, darkgray, black)\nscene Play {\n  bg.pal = dmg\n  wait 1\n}\n";
    assert_eq!(fixes_of(Code::PaletteName, src), 0);
}

#[test]
fn a_name_another_declaration_spells_too_is_left_to_the_author() {
    // `.Red` is the variant, which a rename of every `Red` would break.
    let src = "union Hue { Red, Blue }\npalette Red (white, lightgray, darkgray, black)\nproc f(h: Hue) {\n  if h is .Red { }\n}\nscene Play {\n  bg.pal = Red\n  wait 1\n}\n";
    assert_eq!(fixes_of(Code::PaletteName, src), 0);
}

#[test]
fn a_lowercase_palette_is_not_reported() {
    let src = RED.replace("Red", "red_2");
    let checked = ldh_interp::check_game(
        &[crate::support::file("a.ldh", &src)],
        &ldh_check::CheckOptions::default(),
    )
    .unwrap();
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
}

// ---- D-ORDER ----------------------------------------------------------------

#[test]
fn a_field_after_a_handler_moves_above_it() {
    let src = "actor Ball 8x8 {\n  vx: i8 = 0\n  on press a {\n    hp = 2\n  }\n  hp: u8 = 3\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n";
    let fixed = fixed_clean(Code::Order, src);
    assert_eq!(
        fixed,
        "actor Ball 8x8 {\n  vx: i8 = 0\n  hp: u8 = 3\n  on press a {\n    hp = 2\n  }\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n"
    );
}

#[test]
fn a_field_after_the_script_moves_above_it() {
    let src = "scene Play {\n  wait 1\n  n: u8 = 0\n}\n";
    let fixed = fixed_clean(Code::Order, src);
    assert_eq!(fixed, "scene Play {\n  n: u8 = 0\n  wait 1\n}\n");
}

#[test]
fn the_script_moves_below_late_fields_without_reordering_them() {
    let src = "scene Play {\n  wait 1\n  z: u8 = 0\n  a: u8 = 0\n  loop { yield }\n}\n";
    let fixed = fixed_clean(Code::Order, src);
    assert_eq!(
        fixed,
        "scene Play {\n  z: u8 = 0\n  a: u8 = 0\n  wait 1\n  loop { yield }\n}\n"
    );
}

// ---- D-MIXED-TYPES ----------------------------------------------------------

#[test]
fn the_narrower_operand_is_widened() {
    let src = "var total: u16 = 0\n\nproc score(points: u8) {\n  total = total + points\n}\n";
    let fixed = fixed_clean(Code::MixedTypes, src);
    assert_eq!(
        fixed,
        src.replace("total + points", "total + (points as u16)")
    );
}

#[test]
fn both_operands_are_widened_to_the_type_holding_both() {
    let src = "var left: i16 = 0\n\nproc hurt(hp: u8, d: i8) {\n  left = hp - d\n}\n";
    let fixed = fixed_clean(Code::MixedTypes, src);
    assert_eq!(fixed, src.replace("hp - d", "(hp as i16) - (d as i16)"));
}

#[test]
fn a_cast_that_can_lose_a_value_is_left_to_the_author() {
    // An fx holds no u16 past 127: the cast is interpreter-checked.
    let src = "var p: fx = 0.0\nproc push(n: u16) {\n  p = p + n\n}\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    assert!(r.applied.is_empty() && r.skipped.is_empty(), "{r:?}");
}

#[test]
fn a_compound_assignments_narrowing_cast_is_left_to_the_author() {
    // The remedy writes `n -= w as u8`, which can lose a value.
    let src = "var n: u8 = 0\nproc take(w: u16) {\n  n -= w\n}\n";
    assert_eq!(fixes_of(Code::MixedTypes, src), 0);
}

#[test]
fn a_widening_whose_result_no_longer_fits_is_skipped() {
    // u16 and i16 meet in i32, which `left` cannot hold: D-NARROWING.
    let src = "var left: i16 = 0\n\nproc hurt(hp: u16, d: i16) {\n  left = hp - d\n}\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    assert!(r.applied.is_empty(), "{:?}", r.applied);
    assert_eq!(r.skipped.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.skipped[0].change.code, Code::MixedTypes);
}

/// `a * 2` is a u8 product; casting `a` inside it would widen it too. The
/// source carries D-MIXED-TYPES and never runs, so there is no before side,
/// and no run can tell the two casts apart: a product that does not
/// overflow gives the same number either way, and one that overflows stops
/// the interpreter's debug check. The exact text — the cast around `a * 2`
/// — and the suggestion left for the leaf cast are the check.
#[test]
fn a_compound_operand_is_cast_whole_and_its_leaf_cast_is_a_suggestion() {
    let src = "var r: u16 = 0\nvar a: u8 = 100\nvar b: u16 = 1\nscene Play {\n  r = a * 2 + b\n  wait 1\n}\nstart Play\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    let fixed = crate::support::after(&r, "a.ldh");
    assert_eq!(fixed, src.replace("a * 2 + b", "((a * 2) as u16) + b"));
    assert_eq!(r.suggestions_left, 1, "{r:?}");
    assert!(
        vars(src, 2).is_err(),
        "D-MIXED-TYPES refuses the source, so there is no before side to run"
    );
}

#[test]
fn a_call_argument_is_cast_whole_too() {
    let src = "var r: u32 = 0\nvar a: u8 = 100\nvar b: u16 = 1\nvar c: u32 = 1\nscene Play {\n  r = max(a * 2, b, c)\n  wait 1\n}\nstart Play\n";
    let r = crate::support::fix_one(src, &ldh_fix::FixOptions::default());
    let fixed = crate::support::after(&r, "a.ldh");
    assert_eq!(
        fixed,
        src.replace("max(a * 2, b, c)", "max(((a * 2) as u32), (b as u32), c)")
    );
}

// ---- Runs: the fixed game does what the meant game does ---------------------

/// D-ORDER's fix moves the handler below the field, with each member's
/// own comment; that move, whole and alone, is what this test checks.
/// There is no before-and-after run: the source carries
/// D-ORDER, which refuses it, so the fixed program cannot be compared with
/// it, and a run of the fixed program alone would not tell a move from a
/// rewrite.
#[test]
fn a_moved_field_with_its_comment_moves_whole() {
    let src = "var seen: u8 = 0\nactor Ball 8x8 {\n  vx: i8 = 0\n  // hit points\n  on press a {\n    hp = 2\n  }\n  // after\n  hp: u8 = 3\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  wait 2\n}\nstart Play\n";
    let fixed = fixed_clean(Code::Order, src);
    assert!(
        vars(src, 3).is_err(),
        "D-ORDER refuses the source, so there is no before side to run"
    );
    assert_eq!(
        fixed,
        "var seen: u8 = 0\nactor Ball 8x8 {\n  vx: i8 = 0\n  // after\n  hp: u8 = 3\n  // hit points\n  on press a {\n    hp = 2\n  }\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  wait 2\n}\nstart Play\n"
    );
}

/// D-PALETTE-NAME refuses the source, so a before-and-after run is
/// impossible: the no-fix assertion — every `Red` renamed, byte for byte,
/// and nothing else touched — is the check, and the run is the fixed side's.
#[test]
fn a_renamed_palette_keeps_the_run() {
    let src = "palette Red (white, lightgray, darkgray, black)\nvar cur: palette = Red\nvar n: u8 = 0\nscene Play {\n  cur = Red\n  if cur == Red { n = 1 }\n  wait 1\n}\nstart Play\n";
    let fixed = fixed_clean(Code::PaletteName, src);
    assert!(
        vars(src, 2).is_err(),
        "D-PALETTE-NAME refuses the source, so there is no before side to run"
    );
    assert_eq!(fixed, src.replace("Red", "red"));
    assert_eq!(vars(&fixed, 2).unwrap()["n"], 1);
}

#[test]
fn a_palette_whose_new_name_a_local_holds_is_left_to_the_author() {
    let src = "palette Red (white, lightgray, darkgray, black)\nvar cur: palette = Red\nscene Play {\n  let red = Red\n  cur = red\n  wait 1\n}\nstart Play\n";
    assert_eq!(fixes_of(Code::PaletteName, src), 0);
}
