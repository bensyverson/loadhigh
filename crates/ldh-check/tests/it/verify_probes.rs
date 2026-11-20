//! Verifier probes for 7c566d2 (fixes to the review of 378c471 and
//! 395fab4). Each test asserts the behavior the design requires; a failing
//! test is a finding.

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

fn all_of(src: &str, code: &str) -> Vec<ldh_diag::Diagnostic> {
    full(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

#[track_caller]
fn withheld(src: &str) {
    let ds = all_of(src, "D-PROC-IN-EXPRESSION");
    assert!(
        !ds.is_empty(),
        "no D-PROC-IN-EXPRESSION in {:?}",
        diags(src)
    );
    for d in ds {
        assert!(
            d.fixes.is_empty(),
            "a fix that changes meaning: {:?}\n{}",
            d.fixes,
            fix_all(src)
        );
    }
}

#[track_caller]
fn offered(src: &str) {
    let ds = all_of(src, "D-PROC-IN-EXPRESSION");
    assert!(
        !ds.is_empty(),
        "no D-PROC-IN-EXPRESSION in {:?}",
        diags(src)
    );
    assert!(ds.iter().all(|d| !d.fixes.is_empty()), "{:?}", diags(src));
}

/// Where `s` first occurs in `out`; a missing `s` fails the test, so an
/// order assertion cannot pass on an absence.
#[track_caller]
fn at(out: &str, s: &str) -> usize {
    out.find(s).unwrap_or_else(|| panic!("{s} in {out}"))
}

/// The D-PROC-IN-EXPRESSION whose message starts with `call`; none fails
/// the test, so a check of its fixes is never vacuous.
#[track_caller]
fn hoist_of(src: &str, call: &str) -> ldh_diag::Diagnostic {
    all_of(src, "D-PROC-IN-EXPRESSION")
        .into_iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {:?}", diags(src)))
}

/// Applies every fix of every diagnostic at once, as review_probes3.rs's
/// `fix_all` does.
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

const KILLABLE: &str = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\n";
const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\n";

// ---- S1: text in a variable font is a wait, everywhere -----------------------

#[test]
fn variable_font_text_in_a_handler_is_timed() {
    let src = format!(
        "{FONT}actor A 8x8 {{\n  on press a {{\n    text \"hi\" at (0, 0) font talk\n  }}\n}}\n"
    );
    facts(&src, |f| assert_eq!(f.handlers("A")[0].waits, Waits::Timed));
}

#[test]
fn fixed_font_text_is_not_a_wait() {
    let src = "font big fixed from \"assets/fonts/big.yaff\"\ntask t() {\n  text \"hi\" at (0, 0) font big\n  wait 1\n}\nscene S {\n  await t()\n}\n";
    facts(src, |f| {
        assert_eq!(f.callable("t").unwrap().waits, Waits::Timed)
    });
    let src = "font big fixed from \"assets/fonts/big.yaff\"\ntask t() {\n  text \"hi\" at (0, 0) font big\n}\nscene S {\n  await t()\n}\n";
    has(src, "D-TASK-NEVER-WAITS");
}

#[test]
fn variable_font_text_is_a_wait_for_ref_across_wait() {
    let src = format!(
        "{FONT}{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  text \"hi\" at (0, 0) font talk\n  b.pos.x = 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn variable_font_text_in_a_loop_is_a_wait_for_ref_across_wait() {
    let src = format!(
        "{FONT}{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  loop {{\n    b.pos.x = 1\n    text \"hi\" at (0, 0) font talk\n  }}\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn variable_font_text_satisfies_a_loop_wait() {
    // A loop whose only wait is variable-font text waits each iteration.
    let src =
        format!("{FONT}scene S {{\n  loop {{\n    text \"hi\" at (0, 0) font talk\n  }}\n}}\n");
    let got = diags(&src);
    assert!(
        !got.iter()
            .any(|(c, _, _)| c.contains("NO-WAIT") || c.contains("NEVER-WAITS")),
        "{got:?}"
    );
}

#[test]
fn variable_font_text_ends_the_tick_for_the_write_budget() {
    // Three 48×48 blits are 3 × 66 + 8 = 206 > 170 in one tick; two are
    // 140. Text in a variable font is a primitive wait (04 §7), so the
    // third blit is in a later tick, as it is after `wait 1`.
    let with_wait = "picture a 48x48 from \"a.png\"\nscene S {\n  wait press a\n  blit(a, 0, 0)\n  blit(a, 0, 0)\n  wait 1\n  blit(a, 0, 0)\n}\n";
    lacks(with_wait, "D-WRITES-EXCEED-BUDGET");
    let src = format!(
        "{FONT}picture a 48x48 from \"a.png\"\nscene S {{\n  wait press a\n  blit(a, 0, 0)\n  blit(a, 0, 0)\n  text \"hi\" at (0, 0) font talk\n  blit(a, 0, 0)\n}}\n"
    );
    lacks(&src, "D-WRITES-EXCEED-BUDGET");
}

#[test]
fn variable_font_text_in_a_proc_is_variable_font_no_wait() {
    // 04 §7 ▸ Fonts in text and 08: in a proc it is D-VARIABLE-FONT-NO-WAIT,
    // not D-PROC-WAITS.
    let src = format!("{FONT}proc show() {{\n  text \"over\" at (0, 0) font talk\n}}\n");
    let got = diags(&src);
    assert!(
        !got.iter().any(|(c, _, _)| c == "D-PROC-WAITS")
            && got.iter().any(|(c, _, _)| c == "D-VARIABLE-FONT-NO-WAIT"),
        "{got:?}"
    );
}

// ---- hoist: still wrongly offered? ------------------------------------------

#[test]
fn hoist_withheld_when_proc_writes_a_global_through_inout_read_earlier() {
    // `g + w(&g)`: g is read before w writes it through `a`; hoisting w
    // first makes the read see the write.
    let src = "var g: u8 = 0\nproc w(inout a: u8) -> u8 {\n  a += 1\n  return a\n}\nproc q() {\n  let y = g + w(&g)\n  g = y\n}\n";
    withheld(src);
}

#[test]
fn hoist_withheld_when_proc_writes_own_field_through_actor_ref_read_earlier() {
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  on press a {\n    let y = hp + hurt(self)\n    hp = y\n  }\n}\nproc hurt(b: B) -> u8 {\n  b.hp -= 1\n  return b.hp\n}\n";
    withheld(src);
}

#[test]
fn hoist_withheld_in_compound_assignment_when_proc_writes_the_target() {
    // `g += 1 + p()` reads g, as `g = g + (1 + p())`, before p() writes it.
    let src =
        "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  g += 1 + p()\n}\n";
    withheld(src);
}

#[test]
fn hoist_withheld_after_a_fn_that_reads_what_the_proc_writes() {
    let src = "var g: u8 = 0\nfn rd() -> u8 {\n  return g\n}\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  let y = rd() + p()\n  g = y\n}\n";
    withheld(src);
}

#[test]
fn hoist_withheld_after_rand_when_proc_draws_rand() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  let r = rand(0, 3)\n  return r\n}\nproc q() {\n  let y = rand(0, 3) + p()\n  g = y\n}\n";
    assert!(hoist_of(src, "p()").fixes.is_empty(), "{}", fix_all(src));
}

#[test]
fn hoist_withheld_in_a_while_condition() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nscene S {\n  while 1 + p() < 9 {\n    wait 1\n  }\n}\n";
    withheld(src);
}

#[test]
fn nested_hoists_applied_together_keep_meaning() {
    // pa(pb()) inside an expression: hoisting both must still call pb
    // then pa, each once, and leave no proc inside an expression.
    let src = "var ga: u8 = 0\nvar gb: u8 = 0\nproc pa(x: u8) -> u8 {\n  ga = x\n  return x\n}\nproc pb() -> u8 {\n  gb = 1\n  return 2\n}\nproc q() {\n  let y = 1 + pa(pb())\n  ga = y\n}\n";
    let out = fix_all(src);
    let parse = ldh_syntax::check("t.ldh", &out);
    assert!(parse.errors().is_empty(), "{out}\n{:?}", parse.errors());
    // `proc pb()` and the one call: the probe as first written counted 1,
    // which no output can meet, since the declaration spells `pb()` too.
    assert!(out.matches("pb()").count() == 2, "{out}");
    assert!(out.matches("pa(").count() == 2, "{out}");
    assert!(at(&out, "= pb()") < at(&out, "= pa("), "{out}");
    let codes = diags(&out);
    assert!(
        !codes.iter().any(|(c, _, _)| c == "D-PROC-IN-EXPRESSION"),
        "{out}\n{codes:?}"
    );
}

#[test]
fn independent_hoists_in_one_statement_fold_into_one_fix_and_apply() {
    // Each statement gets one fix, so two fixes never insert at one offset
    // (hoist.rs): pb() moves in pa()'s fix, after it.
    let src = "var ga: u8 = 0\nvar gb: u8 = 0\nproc pa() -> u8 {\n  ga = 1\n  return 1\n}\nproc pb() -> u8 {\n  gb = 1\n  return 2\n}\nproc q() {\n  let y = pa() * 2 + pb()\n  ga = y\n}\n";
    let ds = all_of(src, "D-PROC-IN-EXPRESSION");
    assert_eq!(ds.len(), 2, "{:?}", diags(src));
    assert!(!ds[0].fixes.is_empty() && ds[1].fixes.is_empty(), "{ds:?}");
    let out = fix_all(src);
    lacks(&out, "D-PROC-IN-EXPRESSION");
    assert!(at(&out, "= pa()") < at(&out, "= pb()"), "{out}");
}

#[test]
fn hoist_offered_for_a_for_header_and_repeat_count() {
    let p = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\n";
    offered(&format!(
        "{p}scene S {{\n  repeat 1 + p() {{\n    wait 1\n  }}\n}}\n"
    ));
    offered(&format!(
        "{p}scene S {{\n  for i in 0..1 + p() {{\n    wait 1\n  }}\n}}\n"
    ));
}

#[test]
fn hoisted_call_in_place_index_and_value_keeps_order() {
    // xs[pa()] = 1 + pb(): both hoisted keep pa before pb only if
    // independent; dependent, the second is withheld.
    let src = "var g: u8 = 0\nvar xs: u8[4] = [0, 0, 0, 0]\nproc pa() -> u8 {\n  g += 1\n  return 1\n}\nproc pb() -> u8 {\n  g += 2\n  return 2\n}\nproc q() {\n  xs[pa()] = 1 + pb()\n}\n";
    let ds = all_of(src, "D-PROC-IN-EXPRESSION");
    assert_eq!(ds.len(), 2, "{:?}", diags(src));
    assert!(
        ds.iter().filter(|d| !d.fixes.is_empty()).count() <= 1,
        "{}",
        fix_all(src)
    );
}

#[test]
fn hoist_withheld_when_an_earlier_call_writes_what_the_arguments_read() {
    // `pa() + pb(g)`: pa writes g, then pb's argument reads it. Hoisting
    // pb(g) moves the read of g before pa's write.
    let src = "var g: u8 = 0\nproc pa() -> u8 {\n  g = 5\n  return 1\n}\nproc pb(x: u8) -> u8 {\n  return x\n}\nproc q() {\n  let y = pa() + pb(g)\n  g = y\n}\n";
    assert!(hoist_of(src, "pb(g)").fixes.is_empty(), "{}", fix_all(src));
}

#[test]
fn hoist_withheld_when_a_call_in_the_arguments_writes_what_was_read_before() {
    // `g + pa(pb())`: pb writes g; hoisting pa(pb()) runs pb before the
    // read of g.
    let src = "var g: u8 = 0\nproc pa(x: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  g = 5\n  return 1\n}\nproc q() {\n  let y = g + pa(pb())\n  g = y\n}\n";
    assert!(
        hoist_of(src, "pa(pb())").fixes.is_empty(),
        "{}",
        fix_all(src)
    );
}

// ---- match arms --------------------------------------------------------------

#[test]
fn whole_arm_proc_call_with_wildcard_or_enum_pattern_is_a_statement() {
    let base = "var g: u8 = 0\nproc r(x: u8) {\n  g = x\n}\n";
    lacks(
        &format!("{base}proc q() {{\n  match g {{\n    0 => r(1)\n    _ => r(2)\n  }}\n}}\n"),
        "D-PROC-IN-EXPRESSION",
    );
    lacks(
        &format!(
            "enum Way {{ up, down }}\nvar d: Way = Way.up\n{base}proc q() {{\n  match d {{\n    .up => r(1)\n    .down => r(2)\n  }}\n}}\n"
        ),
        "D-PROC-IN-EXPRESSION",
    );
}

#[test]
fn proc_call_inside_an_arm_expression_is_still_inside_an_expression() {
    let base = "var g: u8 = 0\nproc r(x: u8) -> u8 {\n  g = x\n  return x\n}\nfn h(x: u8) {\n}\n";
    let src = format!(
        "{base}proc q() {{\n  match g {{\n    0 => h(r(1))\n    _ => {{ g = 2 }}\n  }}\n}}\n"
    );
    has(&src, "D-PROC-IN-EXPRESSION");
    withheld(&src);
}

#[test]
fn fn_impure_fixable_when_only_called_as_a_whole_arm() {
    let src = "var g: u8 = 0\nfn f() {\n  g = 1\n}\nproc q() {\n  match g {\n    0 => f()\n    _ => { g = 2 }\n  }\n}\n";
    let d = all_of(src, "D-FN-IMPURE");
    assert_eq!(d.len(), 1, "{:?}", diags(src));
    assert!(!d[0].fixes.is_empty(), "{}", d[0].message);
}

#[test]
fn fn_impure_not_fixable_when_called_in_a_guard() {
    let src = "var g: u8 = 0\nfn f() -> bool {\n  g = 1\n  return true\n}\nproc q() {\n  match g {\n    0 if f() => { g = 3 }\n    _ => { g = 2 }\n  }\n}\n";
    let d = all_of(src, "D-FN-IMPURE");
    assert_eq!(d.len(), 1, "{:?}", diags(src));
    assert!(d[0].fixes.is_empty(), "{}", d[0].message);
}

// ---- D-REF-ACROSS-WAIT -------------------------------------------------------

#[test]
fn while_condition_without_a_wait_in_the_body_is_fine() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  while b.pos.x < 10 {{\n    b.pos.x += 1\n  }}\n  wait 1\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn repeat_count_is_read_on_entry() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  repeat b.pos.x {{\n    wait 1\n  }}\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn awaited_argument_is_read_before_the_wait() {
    let src = format!(
        "{KILLABLE}task t(x: u8) -> u8 {{\n  wait 1\n  return x\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  let n = await t(b.pos.x)\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn awaited_assignment_value_read_before_the_wait() {
    let src = format!(
        "{KILLABLE}var g: u8 = 0\ntask t(x: u8) -> u8 {{\n  wait 1\n  return x\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  g = await t(b.pos.x)\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn let_else_block_runs_after_the_await() {
    let src = format!(
        "{KILLABLE}task t() -> B? {{\n  wait 1\n  return none\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  let c = await t() else {{\n    b.pos.x = 1\n    goto S\n  }}\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn spawn_else_does_not_wait() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  let c = spawn B() in bs else {{ goto S }}\n  b.pos.x = 1\n  wait 1\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn wait_count_then_use_is_across() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  wait b.pos.x\n  b.pos.x = 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

// ---- D-NEGATE-UNSIGNED -------------------------------------------------------

fn negs(src: &str) -> Vec<ldh_diag::Diagnostic> {
    all_of(src, "D-NEGATE-UNSIGNED")
}

#[test]
fn negate_a_parenthesized_sum_wraps_it_whole() {
    let src = "var a: u8 = 3\nvar b: u8 = 1\nproc f() {\n  let n: i16 = -(a + b)\n}\n";
    let d = negs(src);
    assert_eq!(d.len(), 1, "{:?}", diags(src));
    let out = fix_all(src);
    assert!(diags(&out).is_empty(), "{out}\n{:?}", diags(&out));
}

#[test]
fn negate_twice_reports_once() {
    let src = "var a: u8 = 3\nproc f() {\n  let n = - -a\n}\n";
    assert_eq!(diags(src).len(), 1, "{:?}", diags(src));
}

#[test]
fn negate_a_call_result_and_a_u16_field() {
    let src = "record P { x: u16 }\nvar p: P = P(x: 1)\nfn k() -> u8 {\n  return 2\n}\nproc f() {\n  let n = -k()\n  let m = -p.x\n}\n";
    let d = negs(src);
    assert_eq!(d.len(), 2, "{:?}", diags(src));
    let out = fix_all(src);
    assert!(out.contains("-(k() as i16)"), "{out}");
    assert!(out.contains("-(p.x as i32)"), "{out}");
    assert!(diags(&out).is_empty(), "{out}\n{:?}", diags(&out));
}

#[test]
fn negate_fx_px_and_signed_is_fine() {
    for ty in ["i8", "i16", "i32", "fx", "px"] {
        let src = format!("var a: {ty} = 1\nproc f() {{\n  let n = -a\n}}\n");
        lacks(&src, "D-NEGATE-UNSIGNED");
    }
}

#[test]
fn negate_a_negative_literal_and_a_cast_literal() {
    lacks("proc f() {\n  let n: i16 = -300\n}\n", "D-NEGATE-UNSIGNED");
    has("proc f() {\n  let n = -(3 as u8)\n}\n", "D-NEGATE-UNSIGNED");
}

#[test]
fn negate_u32_message_and_no_cascade() {
    let src = "var a: u32 = 3\nproc f() {\n  let n: i32 = -a + 1\n}\n";
    let all = diags(src);
    assert_eq!(all.len(), 1, "{all:?}");
}

// ---- S7: linear in the sites, also within one statement ---------------------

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

/// `n` procs, each writing its own global, all called in one array literal
/// (flat, so no nesting limit bounds it).
fn many_sites_in_one_statement(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!(
            "var g{i}: u8 = 0\nproc p{i}() -> u8 {{\n  g{i} = 1\n  return 1\n}}\n"
        ));
    }
    s.push_str("proc q() {\n  let y = [0");
    for i in 0..n {
        s.push_str(&format!(", p{i}()"));
    }
    s.push_str("]\n}\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_proc_in_expression_sites_in_one_statement_are_linear() {
    let (a, b) = (
        time(&many_sites_in_one_statement(400)),
        time(&many_sites_in_one_statement(1600)),
    );
    let a = a.max(std::time::Duration::from_millis(2));
    // 4x the sites: linear is about 4x; allow 8x.
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
