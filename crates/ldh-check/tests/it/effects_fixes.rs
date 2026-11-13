//! The fixes for the review of ldh-check part 2 (leaf 0bDH0P), beyond the
//! reviewer's probes in review_probes2.rs: Waits as an upper bound, the
//! cycle facts, the composed fixes, and the nested handlers.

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

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

fn facts(src: &str, f: impl FnOnce(&ldh_check::EffectFacts)) {
    let parses = [parse_ok(src)];
    let checked = ldh_check::check(&parses);
    f(&checked.program.effects);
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

/// Applies every fix of every diagnostic (non-overlapping), as `ldh fix`
/// does in one pass.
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

fn first(src: &str, code: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .find(|d| d.code.name() == code)
        .unwrap_or_else(|| panic!("no {code} in {:?}", codes(src)))
}

// ---- Waits is an upper bound ----------------------------------------------

#[test]
fn an_awaited_std_task_makes_a_task_timed() {
    facts(
        "use std.grid\ntask t() { await grid.slide(none, Dir.right, 8, none) }\n",
        |f| assert_eq!(f.callable("t").unwrap().waits, Waits::Timed),
    );
}

#[test]
fn an_awaited_std_task_in_a_let_makes_a_task_timed() {
    facts(
        "use std.grid\ntask t() {\n  let m = await grid.slide(none, Dir.right, 8, none)\n}\n",
        |f| assert_eq!(f.callable("t").unwrap().waits, Waits::Timed),
    );
}

#[test]
fn a_bare_std_call_cannot_wait() {
    // Only a task waits, and a task must be awaited: a call that is not
    // awaited adds no wait, though the facts stay incomplete. The module
    // is one ldh-std does not embed, whose calls' facts are unknown.
    facts(
        "use std.topdown\nproc p() { topdown.push(none, Dir.right) }\n",
        |f| {
            let p = f.callable("p").unwrap();
            assert_eq!(p.waits, Waits::Never);
            assert!(!p.complete);
        },
    );
}

#[test]
fn an_awaited_std_task_reaches_the_caller() {
    facts(
        "use std.grid\ntask t() { await grid.slide(none, Dir.right, 8, none) }\ntask u() { await t() }\n",
        |f| assert_eq!(f.callable("u").unwrap().waits, Waits::Timed),
    );
}

#[test]
fn a_proc_awaiting_a_std_task_waits() {
    has(
        "use std.grid\nproc p() { await grid.slide(none, Dir.right, 8, none) }\n",
        "D-PROC-WAITS",
    );
}

// ---- S2: a task inside an expression ---------------------------------------

#[test]
fn a_task_inside_an_expression_is_task_without_await_and_unfixable() {
    let src =
        "task t() -> u8 {\n  wait 3\n  return 1\n}\nscene S {\n  let x = t() + 1\n  wait 1\n}\n";
    let d = first(src, "D-TASK-WITHOUT-AWAIT");
    assert!(
        d.fixes.is_empty(),
        "await cannot stand inside an expression"
    );
    assert!(d.message.contains("not fixable"), "{}", d.message);
}

// ---- S3: the hoist ---------------------------------------------------------

#[test]
fn no_hoist_out_of_an_if_expression() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  let x = if g > 0 { p() + 1 } else { 0 }\n}\n";
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(d.fixes.is_empty(), "p() runs only when g > 0");
}

#[test]
fn no_hoist_out_of_a_wait_until_condition() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\ntask q() {\n  wait until p() + 1 > 5\n}\n";
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(d.fixes.is_empty(), "the condition is evaluated every tick");
}

#[test]
fn the_hoist_still_applies_in_a_plain_condition() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  if p() + 1 > 3 { g = 0 }\n}\n";
    let d = first(src, "D-PROC-IN-EXPRESSION");
    assert!(!d.fixes.is_empty());
    let out = fix_all(src);
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

#[test]
fn the_hoisted_name_avoids_every_name_in_scope() {
    // `p` is the proc and `p2` a global: neither may be the local.
    let src = "var g: u8 = 0\nvar p2: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc q() {\n  if p() + p2 > 3 { g = 0 }\n}\n";
    let out = fix_all(src);
    assert!(
        !out.contains("let p = ") && !out.contains("let p2 = "),
        "{out}"
    );
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

// ---- S5: references across waits ------------------------------------------

const KILLABLE: &str = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\n";

#[test]
fn an_if_branch_wait_does_not_reach_the_else_branch() {
    let src = format!(
        "{KILLABLE}var c: bool = false\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  if c {{\n    wait 3\n  }} else {{\n    b.pos.x = 1\n  }}\n}}\n"
    );
    lacks(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn a_wait_in_any_race_branch_holds_the_reference_after_the_race() {
    let src = format!(
        "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  race {{\n    wait 3\n  }} with {{\n    yield\n  }}\n  b.pos.x = 1\n}}\n"
    );
    has(&src, "D-REF-ACROSS-WAIT");
}

#[test]
fn a_hit_binding_to_a_protocol_is_checked() {
    let src = "protocol P { hp: u8 }\nactor B: P 8x8 {\n  hp: u8 = 1\n  on press a { kill }\n}\nactor A 8x8 {\n  on hit P as b {\n    wait 3\n    b.pos.x = 1\n  }\n}\n";
    has(src, "D-REF-ACROSS-WAIT");
}

#[test]
fn a_for_variable_is_fresh_each_iteration() {
    let src =
        format!("{KILLABLE}scene S {{\n  for b in bs {{\n    b.pos.x = 1\n    wait 3\n  }}\n}}\n");
    lacks(&src, "D-REF-ACROSS-WAIT");
}

// ---- S6: an awaited built-in ----------------------------------------------

#[test]
// `clear` takes a layer, bg or fixed (01:243, 08 W-SCENE-INHERITS-SCREEN; leaf
// Gq9lnJ built it as `Builtin::Clear(Layer)`), so `clear(0)` is refused.
fn an_awaited_builtin_is_await_not_task_with_its_fix() {
    let src = "scene S {\n  await clear(fixed)\n  wait 1\n}\n";
    let d = first(src, "D-AWAIT-NOT-TASK");
    assert!(!d.fixes.is_empty());
    let out = fix_all(src);
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

// ---- M1: cycles ------------------------------------------------------------

#[test]
fn cycle_facts_do_not_depend_on_declaration_order() {
    let one = "task a() {\n  wait 4\n  await b()\n}\ntask b() { await a() }\n";
    let two = "task b() { await a() }\ntask a() {\n  wait 4\n  await b()\n}\n";
    for src in [one, two] {
        facts(src, |f| {
            for n in ["a", "b"] {
                let e = f.callable(n).unwrap();
                assert_eq!(e.waits, Waits::Timed, "{n} in {src}");
                assert!(!e.complete, "{n} in {src}");
            }
        });
    }
}

#[test]
fn an_untimed_cycle_is_still_timed() {
    // The cycle is rejected (D-RECURSION); its facts take the safe side.
    facts("task a() {\n  yield\n  await a()\n}\n", |f| {
        assert_eq!(f.callable("a").unwrap().waits, Waits::Timed)
    });
}

#[test]
fn cycle_writes_reach_every_member_and_the_caller() {
    let src = "var g: u8 = 0\nproc a() {\n  g = 1\n  b()\n}\nproc b() { a() }\nproc c() { b() }\n";
    facts(src, |f| {
        for n in ["a", "b", "c"] {
            let e = f.callable(n).unwrap();
            assert!(
                e.writes_target(&ldh_check::Target::Global("g".into())),
                "{n}: {e:?}"
            );
        }
    });
}

#[test]
fn recursion_is_still_reported_once() {
    let got = codes("task a() {\n  wait 4\n  await b()\n}\ntask b() { await a() }\n");
    assert_eq!(
        got.iter().filter(|c| *c == "D-RECURSION").count(),
        1,
        "{got:?}"
    );
}

// ---- M2: the two fixes compose --------------------------------------------

#[test]
fn a_bare_call_of_a_never_waiting_task_fixes_in_one_pass() {
    // u never waits: u becomes a proc, and so does t, which only calls it.
    let src = "task u() { }\ntask t() {\n  u()\n}\nscene S {\n  await t()\n  wait 1\n}\n";
    let got = codes(src);
    assert!(!got.iter().any(|c| c == "D-TASK-WITHOUT-AWAIT"), "{got:?}");
    let out = fix_all(src);
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

#[test]
fn a_bare_call_of_a_waiting_task_fixes_in_one_pass() {
    let src = "task u() { wait 1 }\ntask t() {\n  u()\n}\nscene S {\n  await t()\n  wait 1\n}\n";
    let got = codes(src);
    assert!(!got.iter().any(|c| c == "D-TASK-NEVER-WAITS"), "{got:?}");
    let out = fix_all(src);
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

// ---- M3: a fn calling an impure fn ----------------------------------------

#[test]
fn a_fn_calling_an_impure_fn_is_impure_too() {
    let src = "var hp: u8 = 1\nfn g() -> u8 {\n  hp = 2\n  return hp\n}\nfn f() -> u8 {\n  let a = g()\n  return a\n}\nproc h() {\n  let b = f()\n}\n";
    let got: Vec<_> = full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-FN-IMPURE")
        .map(|d| d.item.clone())
        .collect();
    assert_eq!(got.len(), 2, "{got:?}");
    let out = fix_all(src);
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

// ---- M4: handlers inside race and par branches -----------------------------

#[test]
fn the_grammar_takes_no_handler_in_a_race_branch() {
    // So no handler has facts beside its owner's top-level ones (open
    // question 29: 04 and 08 describe a race branch holding a handler).
    for src in [
        "scene S {\n  race {\n    on press a { wait 3 }\n  } with {\n    yield\n  }\n}\n",
        "scene S {\n  par {\n    every frame { yield }\n  } with {\n    yield\n  }\n}\n",
    ] {
        assert!(
            !ldh_syntax::check("t.ldh", src).errors().is_empty(),
            "{src}"
        );
    }
}

// ---- depth -----------------------------------------------------------------

/// Runs `f` on a thread with a 2 MiB stack, the debug default.
fn small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn the_effect_rules_survive_the_deepest_accepted_expression() {
    small_stack(|| {
        // The deepest nesting the parser takes, in a body every effect
        // rule reads: a reference, a proc call in an expression, a wait.
        let mk = |n: usize| {
            let (open, close) = ("(1 + ".repeat(n), ")".repeat(n));
            format!(
                "{KILLABLE}var g: u8 = 0\nproc p() -> u8 {{\n  g += 1\n  return g\n}}\nscene S {{\n  let b = spawn B() in bs else {{ goto S }}\n  wait 1\n  let x: u8 = {open}p(){close}\n  b.pos.x = x\n}}\n"
            )
        };
        let mut n = 1;
        while n < 4000 && ldh_syntax::check("t.ldh", &mk(n * 2)).errors().is_empty() {
            n *= 2;
        }
        while n < 4000 && ldh_syntax::check("t.ldh", &mk(n + 1)).errors().is_empty() {
            n += 1;
        }
        let src = mk(n);
        let got = codes(&src);
        assert!(got.iter().any(|c| c == "D-PROC-IN-EXPRESSION"), "{got:?}");
        let _ = fix_all(&src);
    });
}

#[test]
fn the_effect_rules_survive_the_deepest_accepted_blocks() {
    small_stack(|| {
        // Branches nested as deep as the parser takes, each a race, so
        // every effect rule walks every level.
        let mk = |n: usize| {
            let open = "race {\n wait 1\n} with {\n".repeat(n);
            let close = "}\n".repeat(n);
            format!(
                "{KILLABLE}scene S {{\n  let b = spawn B() in bs else {{ goto S }}\n{open}loop {{ b.pos.x = 1 }}\n{close}}}\n"
            )
        };
        let mut n = 1;
        while n < 4000 && ldh_syntax::check("t.ldh", &mk(n * 2)).errors().is_empty() {
            n *= 2;
        }
        while n < 4000 && ldh_syntax::check("t.ldh", &mk(n + 1)).errors().is_empty() {
            n += 1;
        }
        let got = codes(&mk(n));
        assert!(got.iter().any(|c| c == "D-LOOP-WITHOUT-WAIT"), "{got:?}");
    });
}
