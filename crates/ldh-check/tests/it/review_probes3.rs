//! Review probes for 378c471 and 395fab4 (rev26). Each test asserts the
//! behavior the design requires; a failing test is a finding.

use ldh_check::Waits;

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn diags(src: &str) -> Vec<(String, u32, u32)> {
    full(src)
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.primary.col))
        .collect()
}

fn facts(src: &str, f: impl FnOnce(&ldh_check::EffectFacts)) {
    let parses = [parse_ok(src)];
    let checked = ldh_check::check(&parses);
    f(&checked.program.effects);
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = diags(src);
    assert!(
        !got.iter().any(|(c, _, _)| c == code),
        "want no {code}, got {got:?}"
    );
}

#[track_caller]
fn has(src: &str, code: &str) {
    let got = diags(src);
    assert!(
        got.iter().any(|(c, _, _)| c == code),
        "want {code}, got {got:?}"
    );
}

fn first(src: &str, code: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .find(|d| d.code.name() == code)
        .unwrap_or_else(|| panic!("no {code} in {:?}", diags(src)))
}

#[track_caller]
fn withheld(src: &str) {
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(
        d.fixes.is_empty(),
        "a fix that changes when or whether the call runs: {:?}",
        d.fixes
    );
}

const KILLABLE: &str = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\n";
const P: &str = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\n";

// ---- Waits: upper bound ----------------------------------------------------

#[test]
fn mutual_recursion_without_primitive_wait_is_timed_either_order() {
    for src in [
        "task a() { await b() }\ntask b() { await a() }\nscene S { await a() }\n",
        "task b() { await a() }\ntask a() { await b() }\nscene S { await a() }\n",
    ] {
        facts(src, |f| {
            assert_eq!(f.callable("a").unwrap().waits, Waits::Timed);
            assert_eq!(f.callable("b").unwrap().waits, Waits::Timed);
            assert_eq!(f.script("S").unwrap().waits, Waits::Timed);
        });
    }
}

#[test]
fn task_in_a_spawn_argument_keeps_its_waits() {
    let src = format!(
        "{KILLABLE}task t() -> u8 {{\n  wait 3\n  return 1\n}}\nscene S {{\n  spawn B() in bs\n  let x = 1 + t()\n}}\n"
    );
    facts(&src, |f| {
        assert_eq!(f.script("S").unwrap().waits, Waits::Timed)
    });
}

#[test]
fn untimed_task_awaited_inside_race_branch_keeps_untimed() {
    let src = "task t() { yield }\nscene S {\n  race {\n    await t()\n  } with {\n    wait until false\n  }\n}\n";
    facts(src, |f| {
        assert!(f.script("S").unwrap().waits >= Waits::Untimed)
    });
}

#[test]
fn awaited_task_in_a_handler_is_counted() {
    let src = "task t() { wait 2 }\nactor A 8x8 {\n  on press a {\n    await t()\n  }\n}\n";
    facts(src, |f| assert_eq!(f.handlers("A")[0].waits, Waits::Timed));
}

#[test]
fn text_in_a_variable_font_is_a_primitive_wait() {
    // 04 §7 ▸ Fonts in text: `text` in a variable font is a primitive wait,
    // like `cut`, and `speed N` draws a letter every N ticks.
    let src = "font talk variable from \"assets/fonts/talk.yaff\"\ntask t() {\n  text \"hello\" at (0, 0) font talk speed 2\n}\nscene S {\n  await t()\n}\n";
    facts(src, |f| {
        assert_eq!(f.callable("t").unwrap().waits, Waits::Timed);
        assert_eq!(f.script("S").unwrap().waits, Waits::Timed);
    });
}

#[test]
fn task_drawing_variable_font_text_is_not_never_waits() {
    // Its fix (task -> proc) would make the text D-VARIABLE-FONT-NO-WAIT.
    let src = "font talk variable from \"assets/fonts/talk.yaff\"\ntask t() {\n  text \"hello\" at (0, 0) font talk\n}\nscene S {\n  await t()\n}\n";
    lacks(src, "D-TASK-NEVER-WAITS");
}

// ---- Unknown absorbs ----------------------------------------------------------

#[test]
fn an_unknown_name_gives_one_diagnostic_not_a_cascade() {
    let src = "var hp: u8 = 0\nproc f() {\n  let x = nosuch(1) + 1\n  let y: u8 = x\n  hp = y + x.z\n  if x > 3 { hp = x }\n}\n";
    let got = diags(src);
    assert_eq!(got.len(), 1, "{got:?}");
}

#[test]
fn an_if_expression_of_two_literals_is_unknown_not_a_guess() {
    let src = "var c: bool = false\nproc f() {\n  let x: i8 = if c { 1 } else { -1 }\n  let y: u8 = if c { 200 } else { 255 }\n}\n";
    let got = diags(src);
    assert!(got.is_empty(), "{got:?}");
}

// ---- hoist: withheld where it would change when or whether it runs --------

#[test]
fn hoist_withheld_from_a_match_guard() {
    let src = format!(
        "{P}proc q() {{\n  match g {{\n    0 if p() > 0 => {{ g = 1 }}\n    _ => {{ g = 2 }}\n  }}\n}}\n"
    );
    withheld(&src);
}

#[test]
fn hoist_withheld_when_the_statement_reads_what_the_proc_writes() {
    // `g + p()`: g is read before p() writes it; hoisting p() first makes
    // the read see p()'s write.
    let src = format!("{P}proc q() {{\n  let y = g + p()\n  g = y\n}}\n");
    withheld(&src);
}

// ---- D-REF-ACROSS-WAIT ------------------------------------------------------

#[test]
fn ref_in_while_condition_after_a_wait_in_the_body() {
    // The condition is evaluated again after each iteration's wait.
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  while b.pos.x < 10 {{\n    wait 1\n  }}\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn ref_written_by_an_assignment_whose_value_is_awaited() {
    // `b.pos.x = await t()`: the write happens after t's waits.
    let src = format!(
        "{KILLABLE}task t() -> u8 {{\n  wait 1\n  return 1\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  b.pos.x = await t()\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn ref_after_let_else_whose_value_is_awaited() {
    let src = format!(
        "{KILLABLE}task t() -> B? {{\n  wait 1\n  return none\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  let c = await t() else {{ goto S }}\n  b.pos.x = 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn wait_count_read_at_entry_is_not_across_the_wait() {
    // `wait N` evaluates N when it is entered (04 §3), not across the wait.
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  wait b.pos.x\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn single_kind_killed_by_name_is_killable() {
    let src = "actor B 8x8 {\n}\nscene K {\n  on press a { kill B }\n}\ntask t(b: B) {\n  wait 3\n  b.pos.x = 1\n}\n";
    has(src, "D-REF-ACROSS-WAIT");
}

#[test]
fn kind_killed_through_an_optional_field_is_killable() {
    let src = "actor B 8x8 {\n}\nactor A 8x8 {\n  target: B? = none\n  on press a {\n    if let x = target { kill x }\n  }\n}\ntask t(b: B) {\n  wait 3\n  b.pos.x = 1\n}\n";
    has(src, "D-REF-ACROSS-WAIT");
}

#[test]
fn kind_killed_through_a_pool_loop_is_killable() {
    let src = "actor B 8x8 {\n}\npool bs: B[2]\nscene K {\n  on press a {\n    for x in bs { kill x }\n  }\n}\ntask t(b: B) {\n  wait 3\n  b.pos.x = 1\n}\n";
    has(src, "D-REF-ACROSS-WAIT");
}

#[test]
fn wait_until_condition_is_across_the_wait() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  wait until b.pos.x > 3\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn ref_if_let_binder_across_wait() {
    let src = format!(
        "{KILLABLE}scene S {{\n  if let b = spawn B() in bs {{\n    wait 2\n    b.pos.x = 1\n  }}\n  wait 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

/// Applies every fix of every diagnostic at once, as effects_fixes.rs's
/// `fix_all` does (identical edits once).
fn fix_all(src: &str) -> String {
    let mut edits: Vec<(usize, usize, String)> = full(src)
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    edits.dedup();
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

#[test]
fn two_hoists_in_one_statement_take_different_names() {
    // pa() and pb() both hoist to the same fresh name, so the second let
    // shadows the first and `x + x` reads pb() twice.
    let src = "var g: u8 = 0\nproc pa() -> u8 {\n  g += 1\n  return g\n}\nproc pb() -> u8 {\n  g += 2\n  return g\n}\nproc q() {\n  let y = pa() * 2 + pb()\n  g = y\n}\n";
    let ds: Vec<_> = full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .collect();
    assert_eq!(ds.len(), 2);
    let names: Vec<_> = ds
        .iter()
        .map(|d| d.fixes.last().map(|e| e.replacement.clone()))
        .collect();
    assert_ne!(names[0], names[1], "{}", fix_all(src));
}

#[test]
fn proc_call_as_a_whole_match_arm_is_not_inside_an_expression() {
    // `0 => r(1)` is the arm's body; there is nothing around the call.
    let src = format!(
        "{P}proc r(x: u8) {{\n  g = x\n}}\nproc q() {{\n  match g {{\n    0 => r(1)\n    _ => {{ g = 2 }}\n  }}\n}}\n"
    );
    lacks(&src, "D-PROC-IN-EXPRESSION");
}

// ---- linear time -------------------------------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[track_caller]
fn grows_at_most(small: &str, large: &str, factor: f64) {
    // The best of three runs each: load from other tests only adds time,
    // so the minimum is the closest to the checker's own cost (as
    // tests/linear.rs does).
    let best = |src: &str| (0..3).map(|_| time(src)).min().expect("three runs");
    let (a, b) = (best(small), best(large));
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_proc_in_expression_sites_are_linear() {
    // Each D-PROC-IN-EXPRESSION picks its fresh name by scanning every file.
    let mk = |n: usize| {
        let mut s = String::from(P);
        s.push_str("proc q() {\n");
        for i in 0..n {
            s.push_str(&format!("  let v{i} = p() + 1\n"));
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(500), &mk(2000), 8.0);
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_control_many_pure_fns_are_linear() {
    // The same shape as many_impure_fns_are_linear without the write.
    let mk = |n: usize| {
        let mut s = String::from("var g: u8 = 0\n");
        for i in 0..n {
            s.push_str(&format!("fn f{i}() -> u8 {{\n  return g\n}}\n"));
        }
        s.push_str("proc q() {\n");
        for i in 0..n {
            s.push_str(&format!("  let v{i} = f{i}()\n"));
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_impure_fns_are_linear() {
    // fn_impure scans every call in the program for each impure fn.
    let mk = |n: usize| {
        let mut s = String::from("var g: u8 = 0\n");
        for i in 0..n {
            s.push_str(&format!("fn f{i}() -> u8 {{\n  g = 1\n  return 1\n}}\n"));
        }
        s.push_str("proc q() {\n");
        for i in 0..n {
            s.push_str(&format!("  let v{i} = f{i}()\n"));
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}

#[test]
fn hoist_withheld_from_a_match_arm_call_argument() {
    // The arm runs only when g == 0; hoisting runs p() every time.
    let src = format!(
        "{P}proc r(x: u8) {{\n  g = x\n}}\nproc q() {{\n  match g {{\n    0 => r(p())\n    _ => {{ g = 2 }}\n  }}\n}}\n"
    );
    withheld(&src);
}

#[test]
fn hoist_withheld_from_a_whole_match_arm_call() {
    // r(1) runs only when g == 0; the hoist runs it every time.
    let src = format!(
        "{P}proc r(x: u8) {{\n  g = x\n}}\nproc q() {{\n  match g {{\n    0 => r(1)\n    _ => {{ g = 2 }}\n  }}\n}}\n"
    );
    let d = full(&src)
        .into_iter()
        .find(|d| d.code.name() == "D-PROC-IN-EXPRESSION");
    if let Some(d) = d {
        assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    }
}

#[test]
fn ref_in_loop_body_before_the_wait_is_flagged_on_the_second_iteration() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  loop {{\n    b.pos.x = 1\n    wait 1\n  }}\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}
