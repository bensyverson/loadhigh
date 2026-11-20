//! D-PROC-IN-EXPRESSION's hoist runs the call exactly once, before its
//! statement, so its fix is withheld at every position where the language
//! evaluates an expression zero times, more than once, or outside any
//! statement (08's row; verification of c8a7d07, finding 1 and its
//! siblings). Each position the grammar (ldh-syntax's parser) has is here, or
//! named in the comment at the end with the test that already covers it.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn hoists(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let ds = full(src);
    let others: Vec<_> = ds
        .iter()
        .map(|d| d.code.name())
        .filter(|c| *c != "D-PROC-IN-EXPRESSION")
        .collect();
    assert!(
        others.is_empty(),
        "accepted apart from the hoist: {others:?}\n{src}"
    );
    ds
}

/// `call` is reported as a proc call inside an expression, with no fix.
#[track_caller]
fn withheld(src: &str, call: &str) {
    let ds = hoists(src);
    let d = ds
        .iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no D-PROC-IN-EXPRESSION for {call}: {ds:?}"));
    assert!(
        d.fixes.is_empty(),
        "a fix that runs {call} once: {:?}",
        d.fixes
    );
}

#[track_caller]
fn offered(src: &str, call: &str) {
    let ds = hoists(src);
    let d = ds
        .iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no D-PROC-IN-EXPRESSION for {call}: {ds:?}"));
    assert!(!d.fixes.is_empty(), "fix withheld: {}", d.message);
}

/// No fix anywhere in the program moves `call`.
#[track_caller]
fn never_moved(src: &str, call: &str) {
    for d in full(src) {
        for f in &d.fixes {
            assert!(
                !f.replacement.contains(call),
                "{} moves {call}: {f:?}",
                d.code.name()
            );
        }
    }
}

const K: &str = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\n";

fn scene(body: &str) -> String {
    format!("{K}scene S {{\n{body}  wait 1\n}}\n")
}

// ---- once per live actor, or never: any/all -----------------------------------

#[test]
fn a_proc_nested_in_an_all_predicate_is_not_hoisted() {
    // No `it` in the predicate: a read the facts cannot place would
    // withhold the fix for another reason.
    withheld(
        &scene("  if all(ks, 1 < 1 + p()) {\n    g = 1\n  }\n"),
        "p()",
    );
}

#[test]
fn a_proc_in_a_protocol_any_predicate_is_not_hoisted() {
    let src = format!(
        "protocol Hurt {{ hp: u8 }}\n{}",
        scene("  if any(Hurt, 0 == p()) {\n    g = 1\n  }\n")
    );
    withheld(&src, "p()");
}

#[test]
fn a_call_before_an_any_reading_it_is_hoisted() {
    // Precision: `it.hp` reads K.hp, which p() does not write, so the
    // facts place the predicate's read and the earlier call moves.
    offered(
        &scene("  if 1 + p() > 1 && any(ks, it.hp == 0) {\n    g = 1\n  }\n"),
        "p()",
    );
}

// ---- short-circuit operators ----------------------------------------------------

#[test]
fn the_right_operand_of_and_is_not_hoisted() {
    withheld(&scene("  if g > 0 && p() > 1 {\n    g = 1\n  }\n"), "p()");
}

#[test]
fn the_right_operand_of_or_is_not_hoisted() {
    withheld(&scene("  if g > 0 || p() > 1 {\n    g = 1\n  }\n"), "p()");
}

#[test]
fn the_left_operand_of_and_always_runs_and_is_hoisted() {
    offered(&scene("  if p() > 1 && g > 0 {\n    g = 1\n  }\n"), "p()");
}

// ---- loop conditions and match guards ------------------------------------------------

#[test]
fn a_while_condition_is_not_hoisted() {
    withheld(&scene("  while 1 + p() < 9 {\n    wait 1\n  }\n"), "p()");
}

#[test]
fn a_match_guard_is_not_hoisted() {
    withheld(
        &scene("  match g {\n    0 if 1 + p() > 2 => { g = 1 }\n    _ => { g = 2 }\n  }\n"),
        "p()",
    );
}

#[test]
fn a_match_arm_inner_expression_is_not_hoisted() {
    let src = format!(
        "{K}fn r(x: u8) -> u8 {{\n  return x\n}}\nscene S {{\n  match g {{\n    0 => r(1 + p())\n    _ => {{ g = 2 }}\n  }}\n  wait 1\n}}\n"
    );
    withheld(&src, "p()");
}

#[test]
fn a_timed_wait_count_runs_once_and_is_hoisted() {
    // 04 §3: `wait N` reads N once.
    offered(&scene("  wait 1 + p()\n"), "p()");
}

// ---- a spawn that may fail ---------------------------------------------------------

#[test]
fn a_spawn_argument_is_not_hoisted() {
    // A full pool fails the spawn at the statement (04 ▸ 3); whether its
    // arguments are evaluated then is not designed, so the hoist, which
    // always runs the call, is withheld.
    withheld(
        &scene("  let k = spawn K(hp: 1 + p()) in ks else {\n    goto S\n  }\n  g = k.hp\n"),
        "p()",
    );
}

// ---- handler conditions: each tick, outside any statement ---------------------------

#[test]
fn a_proc_in_a_handler_guard_is_reported_and_not_hoisted() {
    let src = format!("{K}actor A 8x8 {{\n  on press a when 1 + p() > 3 {{\n    g = 0\n  }}\n}}\n");
    withheld(&src, "p()");
}

#[test]
fn a_proc_in_a_when_trigger_is_not_hoisted() {
    let src = format!("{K}scene T {{\n  when 1 + p() > 3 {{\n    g = 0\n  }}\n  wait 1\n}}\n");
    withheld(&src, "p()");
}

#[test]
fn a_handler_guard_is_read_by_its_handler() {
    let src = "var g: u8 = 0\nactor A 8x8 {\n  on press a when g > 3 {\n    g = 0\n  }\n}\n";
    let parses = [parse_ok(src)];
    let checked = ldh_check::check(&parses);
    let hs = checked.program.effects.handlers("A");
    assert_eq!(hs.len(), 1);
    assert!(
        hs[0]
            .reads()
            .any(|t| t == &ldh_check::Target::Global("g".into())),
        "{:?}",
        hs[0]
    );
    assert!(hs[0].complete, "{:?}", hs[0]);
}

// ---- declarations: evaluated outside any body ------------------------------------------
// These positions are not walked as bodies, so no D-PROC-IN-EXPRESSION is
// reported there at all (a gap filed with the report); these prove only
// that no fix moves the call.

#[test]
fn a_proc_in_a_field_default_is_never_moved() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nactor L 8x8 {\n  hp: u8 = 1 + p()\n}\n";
    never_moved(src, "p()");
}

#[test]
fn a_proc_in_a_parameter_default_is_never_moved() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q(n: u8 = 1 + p()) {\n  g = n\n}\n";
    never_moved(src, "p()");
}

// Covered elsewhere: an if-expression's branches
// (effects_fixes::no_hoist_out_of_an_if_expression), a `wait until`
// condition (effects_fixes::no_hoist_out_of_a_wait_until_condition), an
// `else if` condition (effects_sites::hoist_withheld_from_an_else_if_condition),
// any/all predicates (verc8a_probes::rand_in_an_all_predicate_is_not_hoisted,
// proc_in_an_any_predicate_is_not_hoisted), and a `when` trigger's call
// being reported (verc8a_probes::a_proc_call_in_a_when_trigger_is_reported).
