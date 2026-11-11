//! The array rule `[for NAME in A..B: EXPR]` (rulings ▸ Thirty-third round
//! 1, open question 69): an array of B - A elements, its length checked
//! against the declared type (D-TYPE-MISMATCH); in a top-level `let` it is
//! evaluated at compile time and may use its name, and any top-level `let`
//! that reads run-time state is D-LET-NOT-CONSTANT; anywhere else it is a
//! fill, and an expression that uses the name or reads run-time state is
//! D-ARRAY-RULE-NOT-FILL.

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
fn exactly(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.len() == 1 && got[0] == want,
        "want exactly [{want}], got {got:#?}\n{src}"
    );
}

/// `want` is among the diagnostics, whatever else is.
#[track_caller]
fn has(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d == want),
        "want [{want}] among {got:#?}\n{src}"
    );
}

// ---- typing and length ----------------------------------------------------------

#[test]
fn a_rule_of_the_declared_length_is_clean() {
    clean("fn f(n: u16) -> u8 { return 0 }\nlet T: u8[4] = [for i in 0..4: f(i)]\n");
}

#[test]
fn a_rule_of_another_length_is_a_mismatch() {
    exactly(
        "let T: u8[5] = [for i in 0..4: 0]\n",
        "D-TYPE-MISMATCH :1:16 expected u8[5] in let T, found u8[4] ([for i in 0..4: 0])",
    );
    exactly(
        "var g: u8[144] = [for i in 0..100: 0]\n",
        "D-TYPE-MISMATCH :1:18 expected u8[144] in var g, found u8[100] ([for i in 0..100: 0])",
    );
}

#[test]
fn a_rule_with_bounds_that_are_not_literals_is_not_counted() {
    clean("let N: u16 = 4\nlet T: u8[5] = [for i in 0..N: 0]\n");
}

#[test]
fn the_name_is_scoped_to_the_rule() {
    exactly(
        "let T: u8[4] = [for i in 0..4: 0]\nlet U: u16 = i\n",
        "D-UNKNOWN-NAME :2:14 i is not declared; nearest: T, U",
    );
}

#[test]
fn the_element_type_is_expected_in_the_body() {
    // The built-in `Dir`: a program's own is refused (question 181).
    clean("let T: Dir[2] = [for i in 0..2: .up]\n");
}

// ---- outside a top-level let: a fill --------------------------------------------

#[test]
fn a_constant_fill_is_clean() {
    clean("var grid: u8[144] = [for i in 0..144: 0]\n");
    clean("let Z: u8 = 3\nvar t: u8[4] = [for i in 0..4: Z + 1]\n");
}

#[test]
fn a_fill_that_uses_its_name_is_refused_at_the_use() {
    exactly(
        "var grid: u8[4] = [for i in 0..4: i]\n",
        "D-ARRAY-RULE-NOT-FILL :1:35 an array rule outside a top-level let is a fill, so it cannot use its name i (i)",
    );
}

#[test]
fn a_local_fill_that_reads_a_var_is_refused() {
    has(
        "var g: u8 = 1\nproc p() {\n  var t: u8[4] = [for i in 0..4: g]\n}\n",
        "D-ARRAY-RULE-NOT-FILL :3:34 an array rule outside a top-level let is a fill, so it cannot use var g (g)",
    );
}

#[test]
fn a_local_fill_that_reads_a_parameter_is_refused() {
    has(
        "proc p(n: u8) {\n  let t: u8[4] = [for i in 0..4: n]\n}\n",
        "D-ARRAY-RULE-NOT-FILL :2:34 an array rule outside a top-level let is a fill, so it cannot use parameter n (n)",
    );
}

#[test]
fn a_field_default_that_uses_the_name_is_refused() {
    has(
        "actor A 8x8 {\n  buf: u8[4] = [for i in 0..4: i]\n}\n",
        "D-ARRAY-RULE-NOT-FILL :2:32 an array rule outside a top-level let is a fill, so it cannot use its name i (i)",
    );
}

#[test]
fn a_fill_that_calls_a_proc_is_refused() {
    has(
        "var t: u8[4] = [for i in 0..4: rand(0, 3)]\n",
        "D-ARRAY-RULE-NOT-FILL :1:32 an array rule outside a top-level let is a fill, so it cannot use proc rand (rand(0, 3))",
    );
}

// ---- in a top-level let: compile time -------------------------------------------

#[test]
fn a_nested_rule_in_a_top_level_let_may_use_both_names() {
    clean("let T: u8[2][2] = [for i in 0..2: [for j in 0..2: i + j]]\n");
}

#[test]
fn a_top_level_rule_that_reads_a_var_is_refused() {
    exactly(
        "var g: u8 = 1\nlet T: u8[4] = [for i in 0..4: g]\n",
        "D-LET-NOT-CONSTANT :2:32 let T is evaluated at compile time, so it cannot read var g (g)",
    );
}

#[test]
fn a_top_level_rule_whose_fn_reads_a_var_is_refused_at_the_call() {
    exactly(
        "var g: u8 = 1\nfn f(n: u16) -> u8 { return g }\nlet T: u8[4] = [for i in 0..4: f(i)]\n",
        "D-LET-NOT-CONSTANT :3:32 let T is evaluated at compile time, so it cannot read var g (f(i))",
    );
}

#[test]
fn any_top_level_let_that_reads_a_var_is_refused() {
    exactly(
        "var g: u8 = 1\nlet K: u8 = g + 1\n",
        "D-LET-NOT-CONSTANT :2:13 let K is evaluated at compile time, so it cannot read var g (g)",
    );
}

#[test]
fn a_top_level_rule_whose_fn_reads_constants_is_clean() {
    clean("let Z: u8 = 2\nfn f(n: u16) -> u8 { return Z }\nlet T: u8[4] = [for i in 0..4: f(i)]\n");
}
