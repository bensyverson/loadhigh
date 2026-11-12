//! Oracle probes for the core language (design part 12; plan
//! project/2026-11-12-core-language-plan.md). Each is a position where
//! today's checker is silent and the design requires a diagnostic (the
//! inventory's section 2b, project/2026-11-12-sugar-inventory.md, re-run on
//! 2026-11-12 against a fresh build). They are ignored until the one typing
//! entry point lands; the elaborator's work is to turn each green, and a
//! probe that passes before then is a bug in the probe.
//!
//! Run them red: `cargo test -p ldh-check --test it core_probes:: -- --include-ignored`.

fn diagnostics(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

/// Asserts that checking `src` gives a diagnostic with `code`.
#[track_caller]
fn refused(src: &str, code: &str) {
    let got = diagnostics(src);
    assert!(
        got.iter().any(|d| d.starts_with(code)),
        "want {code}, got {got:#?}\n{src}"
    );
}

const DECLS: &str = "game G { target: dmg, edition: 1 }
var x: u8 = 0
var w: u16 = 0
var f: fx = 0
var p: px = 0
var ok: bool = false
";

/// `body` as the statements of a proc, after the declarations.
fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// `body` as the statements of a task, which may wait.
fn in_task(body: &str) -> String {
    format!("{DECLS}task go() {{\n{body}}}\n")
}

// ---- 11. return -----------------------------------------------------------

#[test]
#[ignore = "core: row 11, return 300 from -> u8 (fit: D-LITERAL-RANGE into a place)"]
fn core_return_literal_past_the_result_type() {
    refused(
        &format!("{DECLS}proc r() -> u8 {{\n  return 300\n}}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
#[ignore = "core: row 11, return w (u16) from -> u8 (fit: D-NARROWING)"]
fn core_return_wider_value() {
    refused(
        &format!("{DECLS}proc r() -> u8 {{\n  return w\n}}\n"),
        "D-NARROWING",
    );
}

// ---- 10. union payload ----------------------------------------------------

#[test]
#[ignore = "core: row 10, union payload .Hit(n: 300) (fit: D-LITERAL-RANGE)"]
fn core_union_payload_literal_past_its_type() {
    refused(
        &format!("{DECLS}union Act {{ Hit(n: u8), Run }}\nlet a: Act = .Hit(n: 300)\n"),
        "D-LITERAL-RANGE",
    );
}

// ---- 6 to 9. arguments, spawn arguments, construction fields (q420) -------

#[test]
#[ignore = "core: row 6, call argument w (u16) into a u8 parameter (D-NARROWING, question 420)"]
fn core_call_argument_wider_than_its_parameter() {
    refused(
        &in_proc("  take(w)\n").replace("proc go", "proc take(a: u8) {\n}\nproc go"),
        "D-NARROWING",
    );
}

#[test]
#[ignore = "core: row 7, named argument w (u16) into a u8 parameter (D-NARROWING, question 420)"]
fn core_named_argument_wider_than_its_parameter() {
    refused(
        &in_proc("  take(a: w)\n").replace("proc go", "proc take(a: u8) {\n}\nproc go"),
        "D-NARROWING",
    );
}

#[test]
#[ignore = "core: row 8, spawn argument w (u16) into a u8 field (D-NARROWING, question 420)"]
fn core_spawn_argument_wider_than_its_field() {
    refused(
        &format!(
            "{DECLS}actor A 8x8 {{\n  hp: u8 = 1\n}}\nscene Main {{\n  spawn A(hp: w)\n}}\nstart Main\n"
        ),
        "D-NARROWING",
    );
}

#[test]
#[ignore = "core: row 9, record construction R(a: w) with w (u16) into a u8 field (D-NARROWING, question 420)"]
fn core_construction_field_wider_than_its_field() {
    refused(
        &format!("{DECLS}record R {{ a: u8 = 0 }}\nvar r: R = R(a: w)\n"),
        "D-NARROWING",
    );
}

#[test]
#[ignore = "core: row 10, union payload .Hit(n: w) with w (u16) into a u8 payload (D-NARROWING, question 420)"]
fn core_union_payload_wider_than_its_type() {
    refused(
        &format!("{DECLS}union Act {{ Hit(n: u8), Run }}\nvar a: Act = .Hit(n: w)\n"),
        "D-NARROWING",
    );
}

// ---- 15, 17. table cell, array rule element -------------------------------

#[test]
#[ignore = "core: row 15, table cell 300 in a u8 column (fit: D-LITERAL-RANGE)"]
fn core_table_cell_past_its_column() {
    refused(
        "record R { a: u8 = 0 }\ntable rows: R (a) { ONE: 300 }\n",
        "D-LITERAL-RANGE",
    );
}

#[test]
#[ignore = "core: row 17, array rule element [for i in 0..2: 300] into u8[2] (fit: D-LITERAL-RANGE)"]
fn core_array_rule_element_past_its_type() {
    refused("let ARR: u8[2] = [for i in 0..2: 300]\n", "D-LITERAL-RANGE");
}

// ---- 27. conditions are bool (D-TYPE-MISMATCH, expected bool) -------------

#[test]
#[ignore = "core: row 27, if x with x: u8 (condition is bool: D-TYPE-MISMATCH)"]
fn core_if_condition_not_bool() {
    refused(&in_proc("  if x {\n    x = 1\n  }\n"), "D-TYPE-MISMATCH");
}

#[test]
#[ignore = "core: row 27, while x max 2 with x: u8 (condition is bool: D-TYPE-MISMATCH)"]
fn core_while_condition_not_bool() {
    refused(
        &in_proc("  while x max 2 {\n    x = 1\n  }\n"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
#[ignore = "core: row 27, guard x else with x: u8 (condition is bool: D-TYPE-MISMATCH)"]
fn core_guard_condition_not_bool() {
    refused(
        &in_proc("  guard x else {\n    return\n  }\n"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
#[ignore = "core: row 27, wait until x with x: u8 (condition is bool: D-TYPE-MISMATCH)"]
fn core_wait_until_condition_not_bool() {
    refused(&in_task("  wait until x\n"), "D-TYPE-MISMATCH");
}

#[test]
#[ignore = "core: row 27, x && ok with x: u8 (operand of && is bool: D-TYPE-MISMATCH)"]
fn core_and_operand_not_bool() {
    refused(&in_proc("  let c: bool = x && ok\n"), "D-TYPE-MISMATCH");
}

#[test]
#[ignore = "core: row 27, !x with x: u8 (operand of ! is bool: D-TYPE-MISMATCH)"]
fn core_not_operand_not_bool() {
    refused(&in_proc("  let c: bool = !x\n"), "D-TYPE-MISMATCH");
}

// ---- 28, 29. repeat and max take an integer -------------------------------

#[test]
#[ignore = "core: row 29, repeat 1.5 (a count is an integer: D-TYPE-MISMATCH)"]
fn core_repeat_fixed_literal() {
    refused(
        &in_proc("  repeat 1.5 {\n    x = 1\n  }\n"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
#[ignore = "core: row 29, repeat f with f: fx (a count is an integer: D-TYPE-MISMATCH)"]
fn core_repeat_fixed_value() {
    refused(
        &in_proc("  repeat f {\n    x = 1\n  }\n"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
#[ignore = "core: row 28, while ok max 1.5 (a bound is an integer: D-TYPE-MISMATCH)"]
fn core_while_max_fixed_literal() {
    refused(
        &in_proc("  while ok max 1.5 {\n    x = 1\n  }\n"),
        "D-TYPE-MISMATCH",
    );
}

// ---- 41. emit payloads typed from literals alone --------------------------

#[test]
#[ignore = "core: row 41, emit Ev(300) with on Ev(v) { hp = v } into a u8 hp (payload typed u16: D-NARROWING)"]
fn core_literal_only_emit_types_the_payload() {
    refused(
        &format!(
            "{DECLS}var hp: u8 = 0\nscene Play {{\n  on Ev(v) {{ hp = v }}\n  emit Ev(300)\n}}\nstart Play\n"
        ),
        "D-NARROWING",
    );
}

// ---- 34. an if operand's arms meet in one type ----------------------------

/// Not a core probe: today's arm-by-arm judgment already refuses this with
/// D-MIXED-TYPES, which is the code the design keeps for it (part 12 on an
/// `if` expression), and no other test pinned it. The elaborator must not
/// lose it.
#[test]
fn an_if_operand_with_an_arm_wider_than_its_partner_is_mixed_types() {
    refused(
        &in_proc("  let y = x + (if ok { 1 } else { w })\n"),
        "D-MIXED-TYPES",
    );
}

// ---- constant fold past px's range ----------------------------------------

#[test]
#[ignore = "core: fold, f + (100.0 + 100.0) past fx's range (fit: D-LITERAL-RANGE on the folded constant)"]
fn core_folded_constant_past_fx() {
    refused(
        &in_proc("  let q = f + (100.0 + 100.0)\n"),
        "D-LITERAL-RANGE",
    );
}
