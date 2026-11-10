//! Review probes for bbe2808 (argument order, a task's copied arguments,
//! the array rule). Each test names the behavior it expects and fails at
//! bbe2808; they are the fix's red tests.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn names(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn has_code(src: &str, code: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(code)),
        "want {code}, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn lacks_code(src: &str, code: &str) {
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with(code)),
        "want no {code}, got {got:#?}\n{src}"
    );
}

// ---- high: a table used as an array value is typed T[0] -----------------------
// expr.rs ▸ def_value types a table (and a pool, a protocol) as an array of
// length 0; mismatch.rs now compares array lengths, so every such use
// against a declared array is a false D-TYPE-MISMATCH ("found Segment[0]").

const TRACK: &str = "record Segment { length: u16, curve: i8 }\ntable track: Segment (length, curve) {\n  300 0\n  200 -2\n}\n";

#[test]
fn a_table_passed_where_an_array_of_its_rows_is_expected_is_clean() {
    clean(&format!(
        "{TRACK}fn total(t: Segment[2]) -> u16 {{ return t[0].length }}\nscene Main {{\n  let n = total(track)\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_table_copied_into_an_array_var_is_clean() {
    clean(&format!(
        "{TRACK}var copy: Segment[2] = track\nscene Main {{\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_local_bound_to_a_table_passes_to_an_array_parameter() {
    clean(&format!(
        "{TRACK}fn total(t: Segment[2]) -> u16 {{ return t[0].length }}\nscene Main {{\n  let rows = track\n  let n = total(rows)\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_pool_is_never_reported_as_an_array_of_length_zero() {
    let got = names(
        "actor Shot 8x8 { }\npool shots: Shot[4]\nfn count(xs: Shot[4]) -> u8 { return 0 }\nscene Main {\n  let n = count(shots)\n  wait 1\n}\n",
    );
    assert!(!got.iter().any(|d| d.contains("Shot[0]")), "{got:#?}");
}

// ---- high: W-TASK-COPIES-ARG's sizer overflows ---------------------------------
// task_copy.rs ▸ Sizer::sum adds with `Sum for Option<u32>` and ::union adds
// `1 + largest`, both unchecked: a debug build panics, a release build
// wraps to a wrong byte count.

#[test]
fn a_task_record_whose_size_overflows_u32_does_not_panic() {
    let src =
        "record Big { a: u8[3000000000], b: u8[3000000000] }\ntask t(x: Big) {\n  wait 1\n}\n";
    let r = std::panic::catch_unwind(|| names(src));
    assert!(r.is_ok(), "ldh check panicked");
}

#[test]
fn a_task_union_whose_size_overflows_u32_does_not_panic() {
    let src = "union U { A(x: u8[4294967295]), B }\ntask t(x: U) {\n  wait 1\n}\n";
    let r = std::panic::catch_unwind(|| names(src));
    assert!(r.is_ok(), "ldh check panicked");
}

// ---- medium: D-LET-NOT-CONSTANT misses the run-time built-ins ------------------
// 03 ▸ Arrays and the ruling name "a button" as run-time state; const_let.rs
// ▸ run_time judges only a NameRef resolved to a `var`, and fn_reads only
// effect targets, which have none for ticks/held/camera (effects/storage.rs).

#[test]
fn a_top_level_let_reading_a_button_is_refused() {
    has_code("let T: bool = held.a\n", "D-LET-NOT-CONSTANT");
}

#[test]
fn a_top_level_let_reading_ticks_is_refused() {
    has_code("let T: u16 = ticks\n", "D-LET-NOT-CONSTANT");
}

#[test]
fn a_top_level_let_calling_a_fn_that_reads_a_button_is_refused() {
    has_code(
        "fn a() -> bool { return held.a }\nlet T: bool = a()\n",
        "D-LET-NOT-CONSTANT",
    );
}

// ---- medium: a qualified variant's payload skips the binding rule --------------
// expr.rs ▸ call: a callee `Action.Heal` is an Expr::Field, so params_of is
// never asked and arg_binding never runs; only `.Heal(…)` (implicit.rs) binds.

const ACTION: &str = "union Action { Heal(target: u8, amount: u8), Run }\nvar a: Action = .Run\n";

#[test]
fn a_qualified_variant_payload_follows_the_argument_order_rule() {
    has_code(
        &format!("{ACTION}scene Main {{\n  a = Action.Heal(amount: 2, 1)\n  wait 1\n}}\n"),
        "D-ARG-ORDER",
    );
}

#[test]
fn a_qualified_variant_payload_field_passed_twice_is_refused() {
    has_code(
        &format!("{ACTION}scene Main {{\n  a = Action.Heal(1, target: 2)\n  wait 1\n}}\n"),
        "D-ARG-TWICE",
    );
}

// ---- medium: a record field's default is never typed ---------------------------
// 03 ▸ Arrays names "a field's initializer" as a fill; items.rs types actor
// and scene field defaults (owner_body) but no record field default, so a
// rule there is neither length-checked nor fill-checked (older gap: `record
// R { a: u8 = true }` is clean too).

#[test]
fn a_record_field_default_rule_that_uses_its_name_is_refused() {
    has_code(
        "record Grid { cells: u8[4] = [for i in 0..4: i as u8] }\nscene Main {\n  wait 1\n}\n",
        "D-ARRAY-RULE-NOT-FILL",
    );
}

#[test]
fn a_record_field_default_rule_of_the_wrong_length_is_refused() {
    has_code(
        "record Grid { cells: u8[4] = [for i in 0..5: 0] }\nscene Main {\n  wait 1\n}\n",
        "D-TYPE-MISMATCH",
    );
}

// ---- low: nested rules ------------------------------------------------------------
// array_rule.rs:53 takes the declared element type as the rule's element
// type, so the message names a type the rule does not have, and the
// inner rule's own length is never compared with the declared element's.

#[test]
fn a_nested_rule_mismatch_names_the_rules_own_type() {
    let got = names("let G: u8[2][3] = [for j in 0..2: [for i in 0..3: 0]]\n");
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH") && d.contains("found u8[3][2]")),
        "{got:#?}"
    );
}

#[test]
fn an_inner_rule_of_the_wrong_length_is_refused() {
    has_code(
        "let G: u8[3][2] = [for j in 0..2: [for i in 0..4: 0]]\n",
        "D-TYPE-MISMATCH",
    );
}

// ---- low: a label bound twice still gets a type fix -------------------------------
// The second binding of `a` is typed against `a` and its D-TYPE-MISMATCH
// fix (`true as u8`) leaves `p(1, a: true as u8)`, still D-ARG-TWICE.

#[test]
fn an_argument_passed_twice_gets_no_type_mismatch_fix() {
    lacks_code(
        "var g: u8 = 0\nproc p(a: u8, b: bool = false) {\n  g = a\n}\nscene Main {\n  p(1, a: true)\n  wait 1\n}\n",
        "D-TYPE-MISMATCH",
    );
}
