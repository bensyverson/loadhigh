//! The neighbors of rv6_probes.rs: for each finding of the review of
//! bbe2808, the cases its probe does not cover, the opposite case that must
//! still be refused, and the one that must stay clean.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for an_array_type_whose_length_overflows_u32_is_not_compared:
        // ldh-ir has no type for `u8[5000000000]`, so the elaborator refuses it (question 432).
        // These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// A diagnostic starting with `want` (its code, then its message) is among
/// them.
#[track_caller]
fn has(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(want)),
        "want {want}, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with(code)),
        "want no {code}, got {got:#?}\n{src}"
    );
}

const TRACK: &str = "record Segment { length: u16, curve: i8 }\ntable track: Segment (length, curve) {\n  300 0\n  200 -2\n}\n";

// ---- high 1: a table, a pool or a protocol as an array --------------------------

#[test]
fn a_table_of_another_row_count_is_a_mismatch_naming_its_rows() {
    has(
        &format!(
            "{TRACK}fn total(t: Segment[3]) -> u16 {{ return t[0].length }}\nscene Main {{\n  let n = total(track)\n  wait 1\n}}\n"
        ),
        "D-TYPE-MISMATCH expected Segment[3] in argument t of total, found Segment[2] (track)",
    );
}

#[test]
fn a_table_copied_into_an_array_var_of_another_length_is_a_mismatch() {
    has(
        &format!("{TRACK}var copy: Segment[1] = track\nscene Main {{\n  wait 1\n}}\n"),
        "D-TYPE-MISMATCH expected Segment[1] in var copy, found Segment[2] (track)",
    );
}

#[test]
fn a_declared_array_of_another_length_is_still_a_mismatch() {
    has(
        "var a: u8[4] = [for i in 0..4: 0]\nvar b: u8[3] = a\n",
        "D-TYPE-MISMATCH expected u8[3] in var b, found u8[4] (a)",
    );
}

#[test]
fn an_array_type_whose_length_overflows_u32_is_not_compared() {
    clean("var a: u8[5000000000]\nvar b: u8[4] = a\n");
}

// ---- high 2: the task-copy sizer ------------------------------------------------

#[test]
fn a_task_record_just_within_u32_still_warns_with_its_bytes() {
    has(
        "record Big { a: u8[3000000000] }\ntask t(x: Big) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG task t copies x: Big, 3000000000 bytes",
    );
}

#[test]
fn a_task_union_just_within_u32_still_warns_with_its_bytes() {
    has(
        "union U { A(x: u8[4294967294]), B }\ntask t(x: U) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG task t copies x: U, 4294967295 bytes",
    );
}

#[test]
fn a_task_record_whose_size_overflows_u32_gets_no_warning() {
    lacks(
        "record Big { a: u8[3000000000], b: u8[3000000000] }\ntask t(x: Big) {\n  wait 1\n}\n",
        "W-TASK-COPIES-ARG",
    );
}

// ---- medium 1: run-time built-ins in a top-level let ----------------------------

#[test]
fn a_top_level_let_reading_each_input_built_in_is_refused() {
    for (src, state) in [
        ("let T: bool = pressed.a\n", "pressed"),
        ("let T: bool = released.b\n", "released"),
        ("let T: bool = loading\n", "loading"),
        ("let T: px = camera.x\n", "camera"),
    ] {
        has(
            src,
            &format!(
                "D-LET-NOT-CONSTANT let T is evaluated at compile time, so it cannot read {state}"
            ),
        );
    }
}

#[test]
fn a_top_level_let_calling_a_fn_through_a_fn_that_reads_ticks_is_refused() {
    has(
        "fn a() -> u32 { return ticks }\nfn b() -> u32 { return a() }\nlet T: u32 = b()\n",
        "D-LET-NOT-CONSTANT let T is evaluated at compile time, so it cannot read ticks (b())",
    );
}

#[test]
fn a_top_level_let_over_literals_lets_tables_enums_and_fns_stays_clean() {
    clean(&format!(
        "{TRACK}enum Mood {{ calm, cross }}\nlet A: u8 = 3\nlet B: u8 = A\nfn dbl(x: u8) -> u16 {{ return x as u16 * 2 }}\nlet C: u16 = dbl(B)\nlet D: u16 = track[0].length\nlet E: Mood = Mood.cross\n"
    ));
}

#[test]
fn reading_a_button_outside_a_top_level_let_is_not_refused_by_it() {
    lacks(
        "var v: bool = held.a\nfn a() -> bool { return held.a }\nscene Main {\n  let x = held.a\n  let y = a()\n  wait 1\n}\n",
        "D-LET-NOT-CONSTANT",
    );
}

#[test]
fn a_top_level_rule_reading_run_time_state_is_not_told_to_become_a_var() {
    let ds = diags("var g: u8 = 1\nlet T: u8[4] = [for i in 0..4: g]\n");
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-LET-NOT-CONSTANT")
        .expect("D-LET-NOT-CONSTANT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        !remedy.contains("make it a var") && remedy.contains("loop"),
        "{remedy}"
    );
}

#[test]
fn a_let_that_is_not_a_rule_keeps_the_var_remedy() {
    let ds = diags("var g: u8 = 1\nlet K: u8 = g + 1\n");
    let remedy = ds[0].remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("make it a var set at run time"), "{remedy}");
}

// ---- medium 2: a qualified variant's payload ------------------------------------

const ACTION: &str = "union Action { Heal(target: u8, amount: u8), Run }\nvar a: Action = .Run\n";

#[test]
fn a_qualified_variant_payload_bound_correctly_is_clean() {
    clean(&format!(
        "{ACTION}scene Main {{\n  a = Action.Heal(target: 1, amount: 2)\n  a = Action.Heal(1, amount: 2)\n  a = Action.Heal(1, 2)\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_qualified_variant_call_is_of_its_union() {
    has(
        &format!("{ACTION}var n: u8 = Action.Heal(target: 1, amount: 2)\n"),
        "D-TYPE-MISMATCH expected u8 in var n, found Action",
    );
}

#[test]
fn a_qualified_variant_call_naming_no_variant_is_unknown() {
    has(
        &format!("{ACTION}scene Main {{\n  a = Action.Hael(target: 1, amount: 2)\n  wait 1\n}}\n"),
        "D-UNKNOWN-NAME Action.Hael is not declared",
    );
}

#[test]
fn a_qualified_variant_payload_member_takes_its_field_type() {
    clean(
        "enum Dir2 { up, down }\nunion Move { Step(d: Dir2), Stay }\nvar m: Move = .Stay\nscene Main {\n  m = Move.Step(d: .up)\n  wait 1\n}\n",
    );
}

// ---- medium 3: a record field's default -----------------------------------------

#[test]
fn a_record_field_default_of_the_wrong_kind_is_a_mismatch() {
    has(
        "record R { a: u8 = true }\n",
        "D-TYPE-MISMATCH expected u8 in field a, found bool (true)",
    );
}

#[test]
fn a_record_field_default_naming_nothing_is_unknown() {
    has(
        "record R { a: u8 = nosuch }\n",
        "D-UNKNOWN-NAME nosuch is not declared",
    );
}

#[test]
fn a_record_field_default_fill_and_member_are_clean() {
    clean(
        "enum Mood { calm, cross }\nrecord Grid { cells: u8[4] = [for i in 0..4: 0], m: Mood = .calm, n: u8 = 3 }\n",
    );
}

// ---- low 1: nested rules --------------------------------------------------------

#[test]
fn a_nested_rule_of_the_declared_lengths_is_clean() {
    clean("let G: u8[2][3] = [for j in 0..2: [for i in 0..3: 0]]\n");
}

#[test]
fn a_nested_array_of_another_inner_length_is_a_mismatch() {
    has(
        "var a: u8[2][3]\nvar b: u8[2][4] = a\n",
        "D-TYPE-MISMATCH expected u8[2][4] in var b, found u8[2][3] (a)",
    );
}

// ---- low 2: a parameter bound twice ---------------------------------------------

const P: &str = "var g: u8 = 0\nproc p(a: u8, b: bool = false) {\n  g = a\n}\n";

#[test]
fn an_argument_passed_twice_is_still_refused() {
    has(
        &format!("{P}scene Main {{\n  p(1, a: true)\n  wait 1\n}}\n"),
        "D-ARG-TWICE p: a is passed twice",
    );
}

#[test]
fn the_first_binding_of_a_parameter_is_still_typed() {
    let ds = diags(&format!(
        "{P}scene Main {{\n  p(true, a: 1)\n  wait 1\n}}\n"
    ));
    let m = ds
        .iter()
        .find(|d| d.code.name() == "D-TYPE-MISMATCH")
        .expect("D-TYPE-MISMATCH on the first binding");
    assert!(m.message.contains("found bool (true)"), "{}", m.message);
    assert!(!m.fixes.is_empty(), "the first binding keeps its as fix");
}
