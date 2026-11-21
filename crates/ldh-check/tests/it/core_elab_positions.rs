//! One test or more per row of design part 12 ▸ Positions, through whole
//! programs as shadow mode elaborates them (core_lang/elab/program.rs): a
//! clean program's typed AST shows the value given the row's `want`, and a
//! refused one names the row's site. The table, band and scene-setting
//! rows' wider tests are core_elab_tables.rs's.

use super::core_elab_stmts::{probe, refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "want {want:?} in:\n{t}");
}

#[track_caller]
fn code(d: &str, code: &str, place: &str) {
    assert!(d.starts_with(code), "want {code}, got {d}");
    assert!(d.contains(place), "want {place:?} in {d}");
}

// Row 1: an annotated let/var, a field default, a parameter default, a
// test's set: Exactly(T).

#[test]
fn row_annotated_binding_is_exactly_its_type() {
    has(
        &typed("proc go() {\n  var k: u16 = x\n}"),
        "var k: u16 = widen<u16>(x)",
    );
    code(
        &refused("proc go() {\n  var k: u8 = 300\n}"),
        "D-LITERAL-RANGE",
        "k",
    );
    code(&refused("var g: u8 = 300"), "D-LITERAL-RANGE", "g");
}

#[test]
fn row_field_and_parameter_defaults_are_exactly_their_types() {
    has(
        &typed("actor A 8x8 {\n  hp: u16 = 300\n  loop { yield }\n}"),
        "hp: u16 = 300u16",
    );
    code(
        &refused("actor A 8x8 {\n  hp: u8 = 300\n  loop { yield }\n}"),
        "D-LITERAL-RANGE",
        "hp",
    );
    has(&typed("proc go(n: u16 = 300) {\n}"), "n: u16 = 300u16");
    code(
        &refused("proc go(n: u8 = 300) {\n}"),
        "D-LITERAL-RANGE",
        "n",
    );
    code(&refused("record R { a: u8 = w }"), "D-NARROWING", "a");
}

#[test]
fn row_test_set_is_exactly_the_place() {
    has(&typed("test T \"t\" {\n  set w = 300\n}"), "set w = 300u16");
    code(
        &refused("test T \"t\" {\n  set x = 300\n}"),
        "D-LITERAL-RANGE",
        "x",
    );
}

// Row 2: an unannotated let/var, a destructuring's values, an if let or
// guard let value: Nothing, the binder taking the result.

#[test]
fn row_unannotated_binding_takes_its_value_type() {
    has(
        &typed("proc go() {\n  let k = w\n  x = 1\n}"),
        "let k: u16 = w",
    );
    has(
        &typed("proc go() {\n  let (a, b) = (w, x)\n  w = a\n  x = b\n}"),
        "let (a: u16, b: u8) = (w, x)",
    );
}

#[test]
fn row_if_let_and_guard_let_bind_the_value_type() {
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar b: B? = none\n";
    let t = typed(&format!(
        "{decls}proc go() {{\n  if let c = b {{ c.hp = 2 }}\n  guard let d = b else {{ return }}\n  d.hp = 3\n}}"
    ));
    has(&t, "if let c = b");
    has(&t, "guard let d = b else");
    let t = typed(&format!(
        "{decls}proc go(p: B?) {{\n  if let p {{ p.hp = 2 }}\n}}"
    ));
    has(&t, "if let p = p");
}

// Row 3: an assignment's right side: Exactly(place type).

#[test]
fn row_assignment_is_exactly_the_place_type() {
    has(&typed("proc go() {\n  w = x\n}"), "w = widen<u16>(x)");
    code(&refused("proc go() {\n  x = w\n}"), "D-NARROWING", "x");
}

// Row 4: arguments, spawn arguments, construction fields, union payloads.

#[test]
fn row_arguments_are_exactly_their_parameters() {
    let decls = "proc take(k: u8) {\n}\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  take(3)\n}}")),
        "take(3u8)",
    );
    code(
        &refused(&format!("{decls}proc go() {{\n  take(w)\n}}")),
        "D-NARROWING",
        "k",
    );
}

#[test]
fn row_spawn_arguments_are_exactly_their_fields() {
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\npool bs: B[2]\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  spawn B(hp: 2) in bs\n}}")),
        "spawn B(hp: 2u8) in bs",
    );
    code(
        &refused(&format!(
            "{decls}proc go() {{\n  spawn B(hp: 300) in bs\n}}"
        )),
        "D-LITERAL-RANGE",
        "hp",
    );
    has(
        &typed(&format!(
            "{decls}proc go() {{\n  let s = spawn B(hp: 2) in bs\n}}"
        )),
        "let s: B? = spawn B(hp: 2u8) in bs",
    );
}

#[test]
fn row_construction_fields_and_payloads_are_exactly_their_types() {
    let decls = "record R { a: u8 }\nunion U { Hit(n: u8), Run }\n";
    has(
        &typed(&format!("{decls}var r: R = R(a: 2)")),
        "R { a: 2u8 }",
    );
    code(
        &refused(&format!("{decls}var u: U = .Hit(n: 300)")),
        "D-LITERAL-RANGE",
        "n",
    );
}

// Row 5: an inout argument is place(p), of exactly the parameter's type.

#[test]
fn row_inout_argument_is_a_place_of_exactly_its_type() {
    let decls = "proc bump(inout n: u8) {\n  n += 1\n}\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  bump(&x)\n}}")),
        "bump(&x)",
    );
    code(
        &refused(&format!("{decls}proc go() {{\n  bump(&w)\n}}")),
        "D-TYPE-MISMATCH",
        "w",
    );
}

// Row 6: return e: Exactly(return type).

#[test]
fn row_return_is_exactly_the_result_type() {
    has(
        &typed("fn h() -> u16 {\n  return x\n}"),
        "return widen<u16>(x)",
    );
    code(
        &refused("fn h() -> u8 {\n  return 300\n}"),
        "D-LITERAL-RANGE",
        "return of h",
    );
    code(
        &refused("fn h() -> u8 {\n  return w\n}"),
        "D-NARROWING",
        "h",
    );
}

// Row 7: an array literal's element, an array rule's element, a ring push.

#[test]
fn row_elements_and_ring_pushes_are_exactly_the_element_type() {
    has(
        &typed("var a: u16[2] = [x, 300]"),
        "[widen<u16>(x), 300u16]",
    );
    code(
        &refused("var a: u8[2] = [1, 300]"),
        "D-LITERAL-RANGE",
        "element 1",
    );
    has(
        &typed("var a: u16[3] = [for i in 0..3: x]"),
        "for %0 in 0u8..3u8: widen<u16>(x)",
    );
    let q = "var q: ring<u8, 4>\n";
    has(
        &typed(&format!("{q}proc go() {{\n  q.push(3)\n}}")),
        "ring.push(&q, 3u8)",
    );
    code(
        &refused(&format!("{q}proc go() {{\n  q.push(300)\n}}")),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 8: a table cell: Exactly(column's field type).

#[test]
fn row_table_cells_are_exactly_their_column_type() {
    let t = typed("record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  SLIME: 3\n}");
    has(&t, "SLIME: 3u8");
    code(
        &refused("record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  SLIME: 300\n}"),
        "D-LITERAL-RANGE",
        "column hp of foes",
    );
}

// Row 9: a tuple component: Exactly(component type).

#[test]
fn row_tuple_components_are_exactly_their_component_type() {
    has(
        &typed("proc go() {\n  var p: v2 = (1, 2)\n}"),
        "var p: v2 =",
    );
    code(
        &refused("proc go() {\n  var p: vel2 = (300, 2)\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 10: an operand, a range bound, min/max, a chain compared: Nothing,
// then operands.

#[test]
fn row_operands_meet_under_operands() {
    has(&typed("proc go() {\n  w = w + 1\n}"), "w = (w + 1u16");
    code(
        &refused("proc go() {\n  for i in 0..w { x = 1 }\n  ok = f < w\n}"),
        "D-MIXED-TYPES",
        "",
    );
    has(&typed("proc go() {\n  x = min(x, 3)\n}"), "min(");
}

// Row 11: every condition, and an operand of && || !: Bool.

#[test]
fn row_conditions_are_bool() {
    for (src, of) in [
        ("proc go() {\n  if x { }\n}", "if"),
        ("proc go() {\n  if ok { } else if x { }\n}", "if"),
        ("proc go() {\n  guard x else { return }\n}", "guard"),
        ("proc go() {\n  while x max 3 { }\n}", "while"),
        ("task go() {\n  wait until x\n}", "wait until"),
    ] {
        code(&refused(src), "D-TYPE-MISMATCH", of);
    }
    has(
        &typed("proc go() {\n  if ok && !ok { }\n}"),
        "if (ok && (!ok) : bool)",
    );
}

#[test]
fn row_handler_when_and_match_guard_are_bool() {
    code(
        &refused("actor A 8x8 {\n  on press a when x { }\n  loop { yield }\n}"),
        "D-TYPE-MISMATCH",
        "when",
    );
    code(
        &refused("proc go() {\n  match x {\n    1 if x => { }\n    _ => { }\n  }\n}"),
        "D-TYPE-MISMATCH",
        "match",
    );
}

#[test]
fn row_test_conditions_are_bool() {
    code(
        &refused("test T \"t\" {\n  expect x\n}"),
        "D-TYPE-MISMATCH",
        "expect",
    );
    code(
        &refused("test T \"t\" {\n  expect within 3: x\n}"),
        "D-TYPE-MISMATCH",
        "expect within",
    );
    code(
        &refused("test T \"t\" {\n  hold a until x within 3\n}"),
        "D-TYPE-MISMATCH",
        "hold",
    );
}

// Row 12: repeat n, while … max N, an index: Integer (map NAME[n] is an
// expression form not built, a defect).

#[test]
fn row_counts_and_indexes_are_integers() {
    has(&typed("proc go() {\n  repeat w { }\n}"), "repeat w");
    has(
        &typed("proc go() {\n  var i: i8 = 1\n  repeat i { }\n}"),
        "repeat i",
    );
    code(
        &refused("proc go() {\n  repeat f { }\n}"),
        "D-TYPE-MISMATCH",
        "repeat",
    );
    has(&typed("proc go() {\n  while ok max w { }\n}"), "max w");
    code(
        &refused("proc go() {\n  while ok max ok { }\n}"),
        "D-TYPE-MISMATCH",
        "max",
    );
    has(
        &typed("var a: u8[4] = [0, 0, 0, 0]\nproc go() {\n  a[w] = 1\n}"),
        "a[w]",
    );
}

// Row 13: wait n: Unsigned.

#[test]
fn row_wait_is_unsigned() {
    has(&typed("task go() {\n  wait 300\n}"), "wait 300u16");
    code(
        &refused("task go() {\n  var i: i8 = 1\n  wait i\n}"),
        "D-TYPE-MISMATCH",
        "wait",
    );
}

// Row 14: a test's frame counts: Unsigned.

#[test]
fn row_test_frame_counts_are_unsigned() {
    let t = typed(
        "test T \"t\" {\n  tick 300\n  hold a for 2\n  hold a until ok within 3\n  expect within 4: ok\n}",
    );
    for want in [
        "tick 300u16",
        "hold a for 2u8",
        "within 3u8",
        "expect within 4u8",
    ] {
        has(&t, want);
    }
    code(
        &refused("test T \"t\" {\n  tick ok\n}"),
        "D-TYPE-MISMATCH",
        "tick",
    );
}

// Row 15: a shift count: operands' shift rule.

#[test]
fn row_shift_count_follows_the_shift_rule() {
    has(&typed("proc go() {\n  x = x << 2\n}"), "<<");
    code(
        &refused("proc go() {\n  x = x << 8\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 16: a ?? default: Exactly(a's value type).

#[test]
fn row_coalesce_default_is_exactly_the_value_type() {
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar b: B? = none\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  x = b?.hp ?? 0\n}}")),
        "?? 0u8",
    );
    code(
        &refused(&format!("{decls}proc go() {{\n  x = b?.hp ?? 300\n}}")),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 17: an if expression's arms: the whole's want.

#[test]
fn row_if_expression_arms_take_the_whole_want() {
    has(
        &typed("proc go() {\n  w = if ok { 300 } else { x }\n}"),
        "if ok",
    );
    code(
        &refused("proc go() {\n  x = if ok { 300 } else { 1 }\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 18: an emit's argument: Exactly(the declared type), as a call's
// argument (rulings ▸ Eighty-first round 4).

#[test]
fn row_emit_arguments_expect_the_declared_type() {
    let decls =
        "event Scored(n: u16)\nactor A 8x8 {\n  on Scored(n) { w = n }\n  loop { yield }\n}\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  emit Scored(x)\n}}")),
        "emit Scored(widen<u16>(x))",
    );
    code(
        &refused(&format!("{decls}proc go() {{\n  emit Scored(ok)\n}}")),
        "D-EMIT-MISMATCH",
        "Scored",
    );
}

// Row 19: a match scrutinee: Nothing, each pattern looked up in its type.

#[test]
fn row_match_patterns_are_looked_up_in_the_scrutinee_type() {
    let decls = "enum Mood { calm, mad }\nunion Act { Hit(n: u8), Run }\nvar m: Mood = .calm\nvar a: Act = .Run\n";
    let t = typed(&format!(
        "{decls}proc go() {{\n  match m {{\n    .calm => {{ }}\n    .mad => {{ }}\n  }}\n  match a {{\n    .Hit(n) => {{ x = n }}\n    .Run => {{ }}\n  }}\n  match x {{\n    1 => {{ }}\n    _ => {{ }}\n  }}\n}}"
    ));
    for want in [".calm =>", ".Hit(n) =>", "1u8 =>", "_ =>"] {
        has(&t, want);
    }
}

#[test]
fn row_match_none_arm_on_an_optional_is_refused() {
    // Rulings ▸ Sixty-first round 1: 03 designs no `none` arm.
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar b: B? = none\n";
    let p = probe(&format!(
        "{decls}proc go() {{\n  match b {{\n    none => {{ }}\n    _ => {{ }}\n  }}\n}}"
    ));
    assert!(p.program.is_none());
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    code(&p.diags[0], "D-TYPE-MISMATCH", "match pattern");
}

// Row 20: for p in e: Nothing, the form chosen by the type.

#[test]
fn row_for_chooses_its_form_by_the_iterable_type() {
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\npool bs: B[2]\nprotocol Hp { hp: u8 }\nactor C: Hp 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nrecord Foe { hp: u8 }\ntable foes: Foe (hp) {\n  SLIME: 3\n}\nvar a: u8[3] = [0, 0, 0]\n";
    let t = typed(&format!(
        "{decls}proc go() {{\n  for i in 0..3 {{ x = i }}\n  for (i, e) in a {{ x = e }}\n  for b in bs {{ b.hp = 1 }}\n  for h in Hp {{ h.hp = 1 }}\n  for (k, r) in foes {{ x = r.hp }}\n}}"
    ));
    for want in [
        "for i in 0u8..3u8",
        "for (i, e) in a",
        "for b in bs",
        "for h in Hp",
        "for (k, r) in foes",
    ] {
        has(&t, want);
    }
}

// Row 21: kill e: Nothing; the value must be an actor reference.

#[test]
fn row_kill_takes_an_actor_reference() {
    let decls = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\npool bs: B[2]\n";
    has(
        &typed(&format!(
            "{decls}proc go() {{\n  for b in bs {{ kill b }}\n}}"
        )),
        "kill b",
    );
}

// Row 22: text, say, dialog, menu, fade, as 04 §7 types each: a text
// `Exactly(text)`, `at` two `u8` tile coordinates, fade and speed counts
// `Unsigned`. A `speed` is a variable font's (D-SPEED-FIXED-FONT in the
// game font, 08 Revision 1140), so the text names one.

#[test]
fn row_presentation_operands_are_typed_as_04_7_types_them() {
    let t = typed(
        "font talk variable\nscene S {\n  text \"Hi\" at (1, 2) font talk speed 3\n  await say \"Hello\" speed 2\n  await fade in 8\n  let c = await menu [\"A\", \"B\"] at (6, 10) wrap\n}",
    );
    for want in [
        "text \"Hi\" at (1u8, 2u8)",
        "say \"Hello\"",
        "fade in 8u8",
        "menu",
    ] {
        has(&t, want);
    }
    code(
        &refused("scene S {\n  await say 3\n}"),
        "D-TYPE-MISMATCH",
        "say",
    );
    code(
        &refused("scene S {\n  text \"Hi\" at (300, 2)\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 23: a template hole, a non-literal as operand, a call statement:
// Nothing.

#[test]
fn row_holes_cast_operands_and_call_statements_take_nothing() {
    let decls = "fn g() -> u8 {\n  return 1\n}\n";
    let t = typed(&format!(
        "{decls}scene S {{\n  text \"{{w}}\" at (1, 2)\n  x = w as u8\n  g()\n}}"
    ));
    has(&t, "g()");
}

// Row 24: a literal as operand: the cast's target.

#[test]
fn row_literal_cast_operand_is_judged_against_the_target() {
    has(&typed("proc go() {\n  w = 300 as u16\n}"), "w = ");
    code(
        &refused("proc go() {\n  x = 300 as u8\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}

// Row 25: an x is .V subject: Nothing, then the variant looked up.

#[test]
fn row_is_subject_takes_nothing() {
    let decls = "union Act { Hit(n: u8), Run }\nvar a: Act = .Run\n";
    has(
        &typed(&format!("{decls}proc go() {{\n  ok = a is .Run\n}}")),
        "is",
    );
}

// Row 26: a raster band value: Exactly(band type).

#[test]
fn row_raster_band_is_exactly_its_targets_type() {
    let t = typed("raster wave scroll.x {\n  lines 0..8: 1\n}");
    has(&t, "lines 0..8: 1u8");
    code(
        &refused("raster wave scroll.x {\n  lines 0..8: 300\n}"),
        "D-LITERAL-RANGE",
        "",
    );
}
