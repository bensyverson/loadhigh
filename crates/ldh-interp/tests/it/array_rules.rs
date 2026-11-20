//! Array rules as values (03 ▸ Arrays, rulings ▸ Thirty-third round 1):
//! `[for i in A..B: e]` is B - A elements, `e` evaluated once for each
//! value of `i`, in order. A top-level `let`'s rule may use `i` and call
//! `fn`s; anywhere else it is a fill (D-ARRAY-RULE-NOT-FILL). Leaf IH2f7A:
//! the interpreter refused every rule as "this expression".

use crate::support::{check, input, parse_clean, run};

/// The elements of array `arr` after `ticks` ticks of the program of
/// `decls` and a scene that runs `body`, then copies each element into a
/// traced `u16` each tick (a trace carries scalars only).
fn elements(decls: &str, body: &str, arr: &str, len: usize, ticks: u32) -> Vec<i64> {
    let vars: String = (0..len).map(|i| format!("var e{i}: u16 = 0\n")).collect();
    let copies: String = (0..len)
        .map(|i| format!("    e{i} = {arr}[{i}]\n"))
        .collect();
    let src = format!(
        "{decls}\n{vars}scene S {{\n{body}  loop {{\n{copies}    yield\n  }}\n}}\nstart S\n"
    );
    let r = run(&parse_clean("t.ldh", &src), &input(ticks, &[])).expect("the run");
    let last = r.last().expect("a record");
    (0..len).map(|i| last.vars[&format!("e{i}")]).collect()
}

#[test]
fn a_var_s_fill_starts_every_element() {
    let got = elements("var steps: u8[8] = [for i in 0..8: 3]", "", "steps", 8, 1);
    assert_eq!(got, [3; 8]);
}

#[test]
fn a_top_level_let_s_rule_uses_its_name_and_calls_fns() {
    let decls =
        "fn sq(n: u16) -> u16 {\n  return n * n\n}\nlet SQ: u16[5] = [for i in 0..5: sq(i) + 1]";
    assert_eq!(elements(decls, "", "SQ", 5, 1), [1, 2, 5, 10, 17]);
}

#[test]
fn a_rule_s_bounds_need_not_start_at_zero() {
    let decls = "let D: u16[4] = [for i in 2..6: i * 2]";
    assert_eq!(elements(decls, "", "D", 4, 1), [4, 6, 8, 10]);
}

#[test]
fn a_rule_s_bounds_may_be_constants() {
    let decls = "let N: u16 = 3\nlet D: u16[3] = [for i in 0..N: N - i]";
    assert_eq!(elements(decls, "", "D", 3, 1), [3, 2, 1]);
}

#[test]
fn a_local_fill_runs_in_a_scene() {
    let body = "  let a: u8[4] = [for i in 0..4: 7]\n  t = a\n";
    assert_eq!(elements("var t: u8[4]", body, "t", 4, 1), [7; 4]);
}

#[test]
fn an_assignment_s_fill_overwrites_every_element() {
    let body = "  t = [for i in 0..3: 9]\n  t[1] = 4\n  t = [for i in 0..3: 8]\n";
    assert_eq!(elements("var t: u8[3]", body, "t", 3, 1), [8; 3]);
}

#[test]
fn a_rule_nested_in_a_top_level_let_sees_both_names() {
    let decls =
        "let G: u16[2][3] = [for r in 0..2: [for c in 0..3: r * 10 + c]]\nvar t: u16[3] = G[1]";
    assert_eq!(elements(decls, "", "t", 3, 1), [10, 11, 12]);
}

#[test]
fn a_field_default_s_fill_starts_a_spawned_actor() {
    let decls = "actor A 8x8 {\n  hist: u8[3] = [for i in 0..3: 5]\n}\nvar t: u8[3]";
    assert_eq!(
        elements(decls, "  spawn A\n  t = A.hist\n", "t", 3, 1),
        [5; 3]
    );
}

#[test]
fn a_fill_passed_as_an_argument_is_its_elements() {
    let decls =
        "fn total(xs: u8[3]) -> u8 {\n  return xs[0] + xs[1] * 2 + xs[2] * 3\n}\nvar t: u8[1]";
    let body = "  t[0] = total([for i in 0..3: 2])\n";
    assert_eq!(elements(decls, body, "t", 1, 1), [12]);
}

#[test]
fn a_rule_s_element_that_faults_is_the_constant_s_fault() {
    // A program's fault, not the interpreter's gap: `ldh check` reports it
    // at the let (D-LET-FAULTS), and a run stops before tick 0.
    let src =
        "let T: u8[4] = [for i in 0..4: 12 / (3 - i)]\nscene S {\n  loop { yield }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let ds = ldh_interp::constant_faults(&checked);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert_eq!(ds[0].code, ldh_diag::Code::LetFaults);
    assert!(
        ds[0].message.contains("division by zero"),
        "{}",
        ds[0].message
    );
}
