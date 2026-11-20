//! Verifier probes for d88c959 (the hoist's move check and
//! D-VARIABLE-FONT-NO-WAIT). Each test asserts the behavior the design
//! requires; a failing test is a finding.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

fn all_of(src: &str, code: &str) -> Vec<ldh_diag::Diagnostic> {
    full(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

fn hoists(src: &str) -> Vec<ldh_diag::Diagnostic> {
    all_of(src, "D-PROC-IN-EXPRESSION")
}

/// The hoist diagnostic whose message starts with `call`.
#[track_caller]
fn hoist(src: &str, call: &str) -> ldh_diag::Diagnostic {
    hoists(src)
        .into_iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {:?}", codes(src)))
}

fn apply(src: &str, ds: &[ldh_diag::Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

fn fix_all(src: &str) -> String {
    apply(src, &full(src))
}

#[track_caller]
fn withheld(src: &str, call: &str) {
    let d = hoist(src, call);
    assert!(
        d.fixes.is_empty(),
        "a fix that changes meaning:\n{}",
        fix_all(src)
    );
}

#[track_caller]
fn offered(src: &str, call: &str) {
    let d = hoist(src, call);
    assert!(!d.fixes.is_empty(), "fix withheld: {}", d.message);
}

// ---- aliasing the move check cannot see ------------------------------------

#[test]
fn scene_field_read_bare_and_written_by_name_alias() {
    // In scene Play, `hits` and `Play.hits` are one field. bump() writes it
    // as Play.hits; the statement reads it bare before bump runs. Hoisting
    // bump first makes y read the incremented field.
    let src = "scene Play {\n  hits: u8 = 0\n  let y = hits + bump()\n  hits = y\n  wait 1\n}\nproc bump() -> u8 {\n  Play.hits += 1\n  return 1\n}\n";
    withheld(src, "bump()");
}

#[test]
fn self_field_read_then_write_through_actor_ref() {
    // As verify_probes' `hp + hurt(self)`, spelled `self.hp`.
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  on press a {\n    let y = self.hp + hurt(self)\n    hp = y\n  }\n}\nproc hurt(b: B) -> u8 {\n  b.hp -= 1\n  return b.hp\n}\n";
    withheld(src, "hurt(self)");
}

#[test]
fn actor_field_read_then_proc_writes_it_through_a_pool_loop() {
    // nudge() writes every B's pos.x through the loop's local, which the
    // facts do not record; b.pos.x is read before it runs.
    let src = "actor B 8x8 {\n}\npool bs: B[2]\nproc nudge() -> u8 {\n  for k in bs {\n    k.pos.x = 9\n  }\n  return 1\n}\nscene S {\n  let b = spawn B() in bs else { goto S }\n  let y = b.pos.x + nudge()\n  b.pos.x = y\n  wait 1\n}\n";
    withheld(src, "nudge()");
}

#[test]
fn actor_field_read_then_proc_writes_it_through_a_local_alias() {
    // poke(l) copies its record parameter to a local and writes through
    // the actor reference it holds: the write is not recorded as Param.
    let src = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nrecord Link { a: K }\nproc poke(m: Link) -> u8 {\n  let l = m\n  l.a.hp = 7\n  return 1\n}\nscene S {\n  let k = spawn K() in ks else { goto S }\n  let y = k.hp + poke(Link(a: k))\n  k.hp = y\n  wait 1\n}\n";
    withheld(src, "poke(");
}

#[test]
fn proc_reading_through_self_moves_ahead_of_a_write_through_self() {
    // hurt(self) writes self.hp; peek(self) reads it. Passing `self` makes
    // no event, and a callee's reads through a parameter are not in its
    // facts, so peek looks effect-free and moves ahead of hurt.
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  on press a {\n    let y = hurt(self) + peek(self)\n    hp = y\n  }\n}\nproc hurt(b: B) -> u8 {\n  b.hp -= 1\n  return 1\n}\nproc peek(b: B) -> u8 {\n  return b.hp\n}\n";
    withheld(src, "peek(self)");
}

#[test]
fn pool_loop_write_is_in_the_facts_or_they_are_incomplete() {
    // The facts' contract (facts.rs): writes are a lower bound and
    // `complete` says whether they are all. A write through a loop local
    // that holds an actor reference is neither recorded nor marked.
    let src = "actor B 8x8 {\n}\npool bs: B[2]\nproc nudge() {\n  for k in bs {\n    k.pos.x = 9\n  }\n}\n";
    let parses = [parse_ok(src)];
    let checked = ldh_check::check(&parses);
    let e = checked.program.effects.callable("nudge").unwrap();
    assert!(e.writes().next().is_some() || !e.complete, "{e:?}");
}

// ---- the fix's text ---------------------------------------------------------

#[test]
fn fix_keeps_a_trailing_comment_and_parses() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  return 1\n}\nproc q() {\n  let y = 1 + p() // add one\n  g = y\n}\n";
    let out = fix_all(src);
    assert!(out.contains("// add one"), "{out}");
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    assert!(hoists(&out).is_empty(), "{out}");
}

#[test]
fn fix_of_multiline_arguments_with_a_comment_parses_and_settles() {
    let src = "var g: u8 = 0\nproc pa(x: u8, z: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  return 2\n}\nproc q() {\n  let y = 1 + pa(\n    pb(), // first\n    3)\n  g = y\n}\n";
    let out = fix_all(src);
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    assert!(out.contains("// first"), "{out}");
    assert!(hoists(&out).is_empty(), "{out}");
}

#[test]
fn fix_in_a_tab_indented_body_keeps_the_tab() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n\treturn 1\n}\nproc q() {\n\tlet y = 1 + p()\n\tg = y\n}\n";
    let out = fix_all(src);
    assert!(out.contains("\n\tlet "), "{out:?}");
    assert!(out.contains("\n\tlet y = 1 + "), "{out:?}");
}

#[test]
fn long_head_with_multibyte_text_is_cut_on_a_char_boundary() {
    // The head runs past 60 characters inside a string of multi-byte
    // characters; the quote ends in an ellipsis and holds whole chars.
    let s = "é".repeat(80);
    let src = format!(
        "var g: u8 = 0\nfn f(t: text, x: u8) -> u8 {{\n  return x\n}}\nproc p() -> u8 {{\n  return 1\n}}\nproc q() {{\n  let y = f(\"{s}\", p())\n  g = y\n}}\n"
    );
    let d = hoist(&src, "p()");
    let m = &d.message;
    let want = format!("let y = f(\"{}", "é".repeat(49));
    assert!(m.contains(&format!("{want} …")), "{m}");
}

#[test]
fn a_template_hole_is_not_quoted_as_a_block() {
    // head() cuts at the first `{`, which here is a template hole.
    let src = "var g: u8 = 0\nfn f(t: text, x: u8) -> u8 {\n  return x\n}\nproc p() -> u8 {\n  return 1\n}\nproc q() {\n  let y = f(\"hp {g}\", p())\n  g = y\n}\n";
    let d = hoist(src, "p()");
    assert!(
        d.message.contains("let y = f(\"hp {g}\", p())"),
        "{}",
        d.message
    );
}

#[test]
fn a_multiline_statement_is_quoted_with_an_ellipsis() {
    // Quoting `let y = 1 + pa(` alone reads as the whole expression.
    let src = "var g: u8 = 0\nproc pa(x: u8, z: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  return 2\n}\nproc q() {\n  let y = 1 + pa(\n    pb(),\n    3)\n  g = y\n}\n";
    let d = hoist(src, "pa(");
    assert!(
        d.message.contains("let y = 1 + pa( …") || d.message.contains("let y = 1 + pa(…"),
        "{}",
        d.message
    );
}

#[test]
fn long_head_quote_stays_short_and_fix_still_applies() {
    let names: Vec<String> = (0..30).map(|i| format!("v{i}")).collect();
    let mut src = String::from("proc p() -> u8 {\n  return 1\n}\n");
    for n in &names {
        src.push_str(&format!("var {n}: u8 = 0\n"));
    }
    let sum = names.join(" + ");
    src.push_str(&format!(
        "proc q() {{\n  let y: u16 = {sum} + p()\n  v0 = y as u8\n}}\n"
    ));
    let d = hoist(&src, "p()");
    assert!(d.message.contains(" …"), "{}", d.message);
    assert!(!d.message.contains("v29"), "{}", d.message);
    let out = fix_all(&src);
    assert!(hoists(&out).is_empty(), "{out}");
}

// ---- nests: folded and withheld together -------------------------------------

#[test]
fn folded_inner_with_a_withheld_sibling_keeps_order() {
    // pb writes g, pc reads g: pc may not move ahead of pb, pa may move
    // whole. Applying every fix must still run pb, then pc, then pa.
    let src = "var g: u8 = 0\nproc pa(x: u8, z: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  g = 1\n  return 2\n}\nproc pc() -> u8 {\n  return g\n}\nproc q() {\n  let y = 1 + pa(pb(), pc())\n  g = y\n}\n";
    withheld(src, "pc()");
    let out = fix_all(src);
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} in {out}"));
    assert!(at("= pb()") < at(", pc())"), "{out}");
    assert!(out.contains(" = pa(p, pc())\n  let y = 1 + p"), "{out}");
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
}

#[test]
fn inner_through_a_fn_call_folds_and_parses() {
    // pa(f(pb())): f is a pure fn between two procs.
    let src = "var g: u8 = 0\nfn f(x: u8) -> u8 {\n  return x\n}\nproc pa(x: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  return 2\n}\nproc q() {\n  let y = 1 + pa(f(pb()))\n  g = y\n}\n";
    let out = fix_all(src);
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    assert!(hoists(&out).is_empty(), "{out}");
    assert!(
        out.find("= pb()").unwrap() < out.find("= pa(f(").unwrap(),
        "{out}"
    );
}

#[test]
fn two_independent_top_level_fixes_in_one_statement_apply_together() {
    let src = "var g: u8 = 0\nvar h: u8 = 0\nproc pa() -> u8 {\n  g = 1\n  return 1\n}\nproc pb() -> u8 {\n  h = 1\n  return 2\n}\nproc q() {\n  let y = pa() * 2 + pb()\n  g = y\n}\n";
    let out = fix_all(src);
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    assert!(hoists(&out).is_empty(), "{out}");
    // hoist.rs: "Locals in evaluation order, so the lets read in the order
    // they run": pa runs first in the source, so its let comes first.
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} in {out}"));
    assert!(at("= pa()") < at("= pb()"), "{out}");
}

#[test]
fn hoist_in_an_if_condition_inside_a_block_keeps_its_indent() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  if g > 0 {\n    if 1 + p() > 2 {\n      g = 0\n    }\n  }\n}\n";
    let out = fix_all(src);
    assert!(out.contains("\n    let "), "{out}");
    assert!(hoists(&out).is_empty(), "{out}");
}

// ---- the other direction: fixes withheld that plainly apply ------------------

#[test]
fn actor_ref_write_cannot_alias_a_global_read_before_it() {
    // damage(e) writes e.hp through an actor reference; score is a global
    // var, which no actor reference can reach. The hoist plainly applies.
    let src = "actor E 8x8 {\n  hp: u8 = 3\n}\nvar score: u8 = 0\nproc damage(e: E) -> u8 {\n  e.hp -= 1\n  return 1\n}\ntask t(e: E) {\n  let y = score + damage(e)\n  score = y\n  wait 1\n}\n";
    offered(src, "damage(e)");
}

#[test]
fn left_operand_of_and_always_runs() {
    // `1 + p() > 2 && g > 0`: p is in the left operand, which always runs.
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  if 1 + p() > 2 && g > 0 {\n    g = 0\n  }\n}\n";
    offered(src, "p()");
}

#[test]
fn wait_count_is_evaluated_once() {
    let src =
        "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nscene S {\n  wait 1 + p()\n}\n";
    offered(src, "p()");
}

// ---- D-VARIABLE-FONT-NO-WAIT -------------------------------------------------

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

fn no_wait(src: &str) -> Vec<ldh_diag::Diagnostic> {
    all_of(&format!("{FONT}{src}"), "D-VARIABLE-FONT-NO-WAIT")
}

#[test]
fn the_word_font_inside_the_string_is_not_the_clause() {
    let src = "proc show() {\n  text \"font talk\" at (0, 0) font big\n}\n";
    assert!(
        no_wait(src).is_empty(),
        "{:?}",
        codes(&format!("{FONT}{src}"))
    );
    let src = "proc show() {\n  text \"font talk\" at (0, 0)\n}\n";
    assert!(
        no_wait(src).is_empty(),
        "{:?}",
        codes(&format!("{FONT}{src}"))
    );
}

#[test]
fn a_cut_body_inside_a_proc_reports_once() {
    let src = "scene S {\n  wait 1\n  cut {\n    if true {\n      text \"a\" at (0, 0) font talk\n    }\n  }\n}\n";
    assert_eq!(no_wait(src).len(), 1);
}

#[test]
fn race_without_finally_last_branch_may_wait() {
    let src = "scene S {\n  race {\n    wait 40\n  } with {\n    text \"a\" at (0, 0) font talk\n  }\n}\n";
    assert!(no_wait(src).is_empty());
}

#[test]
fn finally_inside_a_nested_race_branch() {
    let src = "scene S {\n  race {\n    race {\n      wait 4\n    } with {\n      wait 5\n    } finally {\n      text \"a\" at (0, 0) font talk\n    }\n  } with {\n    text \"b\" at (0, 0) font talk\n  }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.len(),
        1,
        "{:?}",
        d.iter().map(|d| &d.message).collect::<Vec<_>>()
    );
}

#[test]
fn a_proc_calling_a_proc_with_variable_text_does_not_get_proc_waits() {
    let src = format!(
        "{FONT}proc inner() {{\n  text \"a\" at (0, 0) font talk\n}}\nproc outer() {{\n  inner()\n}}\n"
    );
    let got = codes(&src);
    assert!(!got.contains(&"D-PROC-WAITS".to_owned()), "{got:?}");
    assert_eq!(
        got.iter()
            .filter(|c| *c == "D-VARIABLE-FONT-NO-WAIT")
            .count(),
        1,
        "{got:?}"
    );
}

#[test]
fn calling_the_refused_proc_does_not_cascade() {
    // One error for one mistake: the call site of show() is a proc call
    // statement, and nothing there is wrong.
    let src = format!(
        "{FONT}proc show() {{\n  text \"a\" at (0, 0) font talk\n}}\nscene S {{\n  show()\n  wait 1\n}}\n"
    );
    let got = codes(&src);
    assert_eq!(got, ["D-VARIABLE-FONT-NO-WAIT"], "{got:?}");
}

#[test]
fn variable_text_in_a_branch_does_not_reset_the_other_branch() {
    // Two blits in one branch and variable text in the other: the tick
    // after the if is the heavier branch's, and a third blit exceeds.
    let src = format!(
        "{FONT}var g: u8 = 0\npicture a 48x48 from \"a.png\"\nscene S {{\n  wait press a\n  if g > 0 {{\n    blit(a, 0, 0)\n    blit(a, 0, 0)\n  }} else {{\n    text \"hi\" at (0, 0) font talk\n  }}\n  blit(a, 0, 0)\n}}\n"
    );
    assert!(
        codes(&src).contains(&"D-WRITES-EXCEED-BUDGET".to_owned()),
        "{:?}",
        codes(&src)
    );
}

// ---- linear time ------------------------------------------------------------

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

/// `n` nested ifs on one line, each condition holding a proc call.
fn nested_ifs_on_one_line(n: usize) -> String {
    let mut s =
        String::from("var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  ");
    for _ in 0..n {
        s.push_str("if 1 + p() > 0 { ");
    }
    s.push_str("g = 0");
    for _ in 0..n {
        s.push_str(" }");
    }
    s.push_str("\n}\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_nested_statements_on_one_line_are_linear() {
    let a = time(&nested_ifs_on_one_line(60));
    let b = time(&nested_ifs_on_one_line(240));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

/// `n` independent proc calls in one flat statement.
fn many_calls(n: usize) -> String {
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
fn prerelease_timing_many_calls_in_one_statement_are_linear_at_scale() {
    let a = time(&many_calls(1000));
    let b = time(&many_calls(4000));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

/// A nest `p(p(p(…p(0)…)))` of depth `n`, inside an expression.
fn deep_nest(n: usize) -> String {
    let mut s = String::from(
        "var g: u8 = 0\nproc p(x: u8) -> u8 {\n  g = x\n  return x\n}\nproc q() {\n  let y = 1 + ",
    );
    for _ in 0..n {
        s.push_str("p(");
    }
    s.push('0');
    for _ in 0..n {
        s.push(')');
    }
    s.push_str("\n}\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_deep_nest_is_linear_and_one_fix() {
    // The check is superlinear in nesting depth (capped at 256) with or
    // without the hoist (control_deep_fn_nest_timing); assert only that the
    // hoist's share stays a constant factor of the fn nest's cost.
    let fn_nest = |n: usize| {
        deep_nest(n).replace("proc p(x: u8) -> u8 {\n  g = x\n", "fn p(x: u8) -> u8 {\n")
    };
    let (procs, fns) = (time(&deep_nest(240)), time(&fn_nest(240)));
    let fns = fns.max(std::time::Duration::from_millis(2));
    assert!(
        procs.as_secs_f64() <= fns.as_secs_f64() * 4.0,
        "{procs:?} vs {fns:?}"
    );
    let src = deep_nest(40);
    let with_fix = hoists(&src)
        .into_iter()
        .filter(|d| !d.fixes.is_empty())
        .count();
    assert!(with_fix <= 1, "{with_fix}");
}

/// Control for the deep nest: the same nest of a fn, which no hoist
/// reports. Not a finding by itself; it separates the hoist's cost.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_control_deep_fn_nest_timing() {
    let f = |n: usize| {
        deep_nest(n).replace("proc p(x: u8) -> u8 {\n  g = x\n", "fn p(x: u8) -> u8 {\n")
    };
    let a = time(&f(60));
    let b = time(&f(240));
    eprintln!("fn nest: {a:?} then {b:?}");
}

/// verify_probes.rs's loops over `all_of(…)` that filter by message pass
/// vacuously when no diagnostic matches; these sources must report.
#[test]
fn verify_probes_filtered_loops_are_not_vacuous() {
    let rand = "var g: u8 = 0\nproc p() -> u8 {\n  let r = rand(0, 3)\n  return r\n}\nproc q() {\n  let y = rand(0, 3) + p()\n  g = y\n}\n";
    withheld(rand, "p()");
    let earlier = "var g: u8 = 0\nproc pa() -> u8 {\n  g = 5\n  return 1\n}\nproc pb(x: u8) -> u8 {\n  return x\n}\nproc q() {\n  let y = pa() + pb(g)\n  g = y\n}\n";
    withheld(earlier, "pb(g)");
    let nested = "var g: u8 = 0\nproc pa(x: u8) -> u8 {\n  return x\n}\nproc pb() -> u8 {\n  g = 5\n  return 1\n}\nproc q() {\n  let y = g + pa(pb())\n  g = y\n}\n";
    withheld(nested, "pa(pb())");
}
