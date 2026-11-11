//! The fixes for the review of 378c471 and 395fab4 (leaf dc0jmP), beyond
//! the reviewer's probes in review_probes3.rs: `text` in a variable font
//! as a wait in every pass, a whole match-arm call (rulings ▸ Twenty-sixth
//! round 8), the hoist's order check, and `let … else` after an await.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

#[track_caller]
fn has(src: &str, code: &str) {
    let got = codes(src);
    assert!(got.iter().any(|c| c == code), "want {code}, got {got:?}");
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = codes(src);
    assert!(
        !got.iter().any(|c| c == code),
        "want no {code}, got {got:?}"
    );
}

#[track_caller]
fn first(src: &str, code: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .find(|d| d.code.name() == code)
        .unwrap_or_else(|| panic!("no {code} in {:?}", codes(src)))
}

const KILLABLE: &str = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\n";
const TALK: &str = "font talk variable from \"assets/fonts/talk.yaff\"\n";
const PLAIN: &str = "font plain fixed from \"assets/fonts/plain.yaff\"\n";

// ---- text in a variable font waits, everywhere -------------------------------

#[test]
fn a_loop_drawing_variable_font_text_waits() {
    let src =
        format!("{TALK}task t() {{\n  loop {{\n    text \"hi\" at (0, 0) font talk\n  }}\n}}\n");
    lacks(&src, "D-LOOP-WITHOUT-WAIT");
}

#[test]
fn a_reference_is_held_across_variable_font_text() {
    let src = format!(
        "{KILLABLE}{TALK}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  text \"hi\" at (0, 0) font talk\n  b.pos.x = 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn text_in_a_fixed_font_does_not_wait() {
    let src = format!(
        "{PLAIN}task t() {{\n  text \"hi\" at (0, 0) font plain\n}}\nscene S {{\n  await t()\n}}\n"
    );
    has(&src, "D-TASK-NEVER-WAITS");
}

// ---- a whole match-arm call ----------------------------------------------------

#[test]
fn an_impure_fn_called_as_a_whole_arm_is_fixable() {
    // After the fix, `0 => f()` is a proc call that counts as a statement.
    let src = "var g: u8 = 0\nfn f() -> u8 {\n  g = 1\n  return 1\n}\nproc q() {\n  match g {\n    0 => f()\n    _ => { g = 2 }\n  }\n}\n";
    let d = first(src, "D-FN-IMPURE");
    assert!(!d.fixes.is_empty(), "{}", d.message);
}

#[test]
fn an_impure_fn_called_inside_an_arm_expression_is_not_fixable() {
    let src = "var g: u8 = 0\nfn f() -> u8 {\n  g = 1\n  return 1\n}\nfn r(x: u8) -> u8 {\n  return x\n}\nproc q() {\n  match g {\n    0 => r(f())\n    _ => { g = 2 }\n  }\n}\n";
    let d = first(src, "D-FN-IMPURE");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

#[test]
fn a_task_called_bare_as_a_whole_arm_gets_no_await_fix() {
    // `await` cannot stand as an arm's expression (02 ▸ Notes on the
    // grammar), so inserting it would not parse.
    let src = "var g: u8 = 0\ntask t() {\n  wait 1\n}\nscene S {\n  match g {\n    0 => t()\n    _ => { g = 2 }\n  }\n  wait 1\n}\n";
    let d = first(src, "D-TASK-WITHOUT-AWAIT");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

#[test]
fn a_task_inside_an_expression_carries_08s_note() {
    // 08's D-TASK-WITHOUT-AWAIT row (rulings ▸ Twenty-sixth round 5).
    let src = "task step(d: u8) -> u8 {\n  wait 1\n  return d\n}\nscene S {\n  let x = step(2) + 1\n  wait 1\n}\n";
    let d = first(src, "D-TASK-WITHOUT-AWAIT");
    assert_eq!(
        d.message,
        "step is a task; calling it without await discards its waits; not fixable: await cannot stand inside an expression; bind it first: let v = await step(2)"
    );
}

/// The remedy is one that can be followed where the call stands (review
/// rv16): `write await step(2)` is right for a call that is a statement or
/// a whole right-hand side, and its fix writes it; inside an expression or
/// a hole, `await` cannot stand, so the call is awaited in a statement
/// before and its result used; as a whole match arm, the arm becomes a
/// block.
#[test]
fn a_task_inside_an_expression_or_a_hole_is_told_to_await_it_before() {
    let task = "task step(d: u8) -> u8 {\n  wait 1\n  return d\n}\n";
    let inner = "await it in a statement before and use the result: let v = await step(2), or make step a proc";
    for body in [
        "  let x = step(2) + 1\n",
        "  text \"{step(2)}\" at (0, 0)\n",
    ] {
        let src = format!("{task}scene S {{\n{body}  wait 1\n}}\n");
        let d = first(&src, "D-TASK-WITHOUT-AWAIT");
        assert_eq!(d.remedy.as_deref(), Some(inner), "{body}");
        assert!(d.fixes.is_empty(), "{body}");
    }
    let src = format!(
        "var g: u8 = 0\n{task}scene S {{\n  match g {{\n    0 => step(2)\n    _ => {{ g = 2 }}\n  }}\n  wait 1\n}}\n"
    );
    let d = first(&src, "D-TASK-WITHOUT-AWAIT");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write the arm as a block, { await step(2) }, or make step a proc")
    );
    let src = format!("{task}scene S {{\n  step(2)\n  wait 1\n}}\n");
    let d = first(&src, "D-TASK-WITHOUT-AWAIT");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write await step(2), or make step a proc")
    );
    assert!(!d.fixes.is_empty());
}

// ---- the hoist keeps the statement's order ------------------------------------

const PROCS: &str = "var g: u8 = 0\nvar h: u8 = 0\nproc ph() -> u8 {\n  h += 1\n  return 1\n}\nproc pg() -> u8 {\n  g = h\n  return g\n}\n";

#[test]
fn hoist_withheld_when_an_earlier_call_writes_what_the_proc_reads() {
    // ph() writes h before pg() reads it; hoisting pg() alone reads h first.
    let src = format!("{PROCS}proc q() {{\n  let y = ph() + pg()\n  g = y\n}}\n");
    let ds: Vec<_> = full(&src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .collect();
    assert_eq!(ds.len(), 2);
    assert!(!ds[0].fixes.is_empty(), "ph() runs first already");
    assert!(ds[1].fixes.is_empty(), "{:?}", ds[1].fixes);
}

#[test]
fn hoist_applies_past_an_unrelated_earlier_read() {
    let src = format!("{PROCS}proc q() {{\n  let y = g + ph()\n  g = y\n}}\n");
    let d = first(&src, "D-PROC-IN-EXPRESSION");
    assert!(!d.fixes.is_empty());
}

#[test]
fn hoist_withheld_past_a_local_when_the_proc_writes_through_a_parameter() {
    let src = "actor B 8x8 {\n}\nproc w(b: B) -> u8 {\n  b.pos.x = 1\n  return 1\n}\ntask q(b: B) {\n  let y = b.pos.x + w(b)\n  wait 1\n}\n";
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

#[test]
fn hoist_withheld_from_an_else_if_condition() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  if g == 0 {\n    g = 1\n  } else if p() + 1 == 0 {\n    g = 2\n  }\n}\n";
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

// ---- let … else after an await ---------------------------------------------------

#[test]
fn a_let_else_block_runs_after_the_await() {
    let src = format!(
        "{KILLABLE}task t() -> B? {{\n  wait 1\n  return none\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  let c = await t() else {{\n    b.pos.x = 1\n    goto S\n  }}\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}
