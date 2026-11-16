//! Review rv27's probes of commit 83a7edc (leaf eSKQC0): the statement
//! dispatch split, `Running::Body`, constants evaluated once, the depth
//! guard's new charges, `left_chain`, and the S1 rule. Every program here
//! passes `ldh check`, except those run through `stopped` (D-FINALLY-EFFECT
//! since question 365, leaf `ItxAsF`). A probe that shows a bug asserts the correct
//! behavior and is ignored with its finding's number.

use ldh_interp::RunError;
use ldh_ir::Button::A;
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Asserts that `ldh check` refuses `body` with `code` alone and that the
/// interpreter does not run it (support.rs ▸ not_run).
fn not_run(body: &str, code: &str) {
    crate::support::not_run(&parse_clean("t.ldh", &format!("{HEAD}{body}")), code);
}

fn outcome(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[Button])],
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys))
}

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    outcome(body, ticks, keys).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

// ---- S1: an emitter whose slot is killed stops when its emit returns ----

/// A `finally` body run because its trail stopped at `kill self` runs to
/// its end: its `emit` entered no handler that killed the slot (the slot
/// was killed before), so question 320 (b) does not apply, and 04 ▸ 4
/// runs a `finally` whole. Before 83a7edc `fin = 1` ran.
#[test]
fn f1_a_finally_after_kill_self_runs_past_its_emit() {
    let src = "var fin: u8 = 0
var pinged: u8 = 0
actor E 8x8 {
  race {
    yield
    kill self
  } with {
    wait 9
  } finally {
    emit ping
    fin = 1
  }
}
scene S {
  on ping {
    pinged += 1
  }
  spawn E
  loop { yield }
}
start S
";
    not_run(src, "D-FINALLY-EFFECT");
}

/// The same when phase 5 aborts a slot another owner killed: its trails'
/// `finally` bodies run whole.
#[test]
fn f1_a_finally_run_by_phase5_runs_past_its_emit() {
    let src = "var fin: u8 = 0
var pinged: u8 = 0
pool es: E[1]
actor E 8x8 {
  race {
    wait 9
  } with {
    wait 8
  } finally {
    emit ping
    fin = 1
  }
}
scene S {
  on ping {
    pinged += 1
  }
  spawn E in es
  wait 2
  for e in es {
    kill e
  }
  loop { yield }
}
start S
";
    not_run(src, "D-FINALLY-EFFECT");
}

/// A slot killed this tick is not reused by a spawn the same tick: the
/// emitter's handler kills it and spawns into the full pool, which
/// refuses until phase 5 frees the slot.
#[test]
fn s1_a_slot_killed_this_tick_is_not_reused_by_a_spawn() {
    let src = "var refused: u8 = 0
var after: u8 = 0
pool es: E[1]
actor E 8x8 {
  on press a {
    emit boom
    after = 1
  }
  loop { yield }
}
scene S {
  on boom {
    for e in es {
      kill e
    }
    spawn E in es else {
      refused = 1
    }
  }
  spawn E in es
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "refused"), [0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    let pools: Vec<u32> = r.iter().map(|t| t.pools["es"]).collect();
    assert_eq!(pools, [1, 0, 0]);
}

/// An `emit` nested in an `emit`: the inner handler kills the outer
/// emitter; the middle handler (the scene's, alive) goes on, the outer
/// emitter stops when its `emit` returns.
#[test]
fn s1_an_outer_emitter_killed_by_a_nested_emit_stops() {
    let src = "var after: u8 = 0
var mid: u8 = 0
pool es: E[1]
actor E 8x8 {
  on press a {
    emit e1
    after = 1
  }
  loop { yield }
}
scene S {
  on e1 {
    emit e2
    mid = 1
  }
  on e2 {
    for e in es {
      kill e
    }
  }
  spawn E in es
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "mid"), [0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// The emit in a proc called by the emitter: the proc's caller stops.
#[test]
fn s1_an_emit_in_a_proc_stops_its_calling_trail() {
    let src = "var after: u8 = 0
var inner: u8 = 0
proc fire() {
  emit boom
  inner = 1
}
actor E 8x8 {
  on press a {
    fire()
    after = 1
  }
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "inner"), [0, 0, 0]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// The emit in one branch of a race whose other branch has not run yet
/// this turn: the trail stops, the later branch does not run, and the
/// race's `finally` runs once.
#[test]
fn s1_an_emit_in_a_race_branch_stops_the_later_branches() {
    let src = "var later: u8 = 0
var fin: u8 = 0
actor E 8x8 {
  on press a {
    race {
      emit boom
      wait 5
    } with {
      later = 1
      wait 5
    } finally {
      fin += 1
    }
  }
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "later"), [0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
}

/// A proc called in an expression whose `emit` kills its caller's slot:
/// under question 320 (b) the trail stops; it must not be a typed
/// Unsupported on a program that ran before 83a7edc.
#[test]
fn f3_a_proc_in_an_expression_whose_emit_kills_the_caller() {
    let src = "var after: u8 = 0
var v: u8 = 0
proc fire() -> u8 {
  emit boom
  return 1
}
actor E 8x8 {
  on press a {
    v = fire()
    after = 1
  }
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = outcome(src, 3, &[(1, &[A])]);
    let r = r.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

// ---- Constants ----

/// A constant read only in the right operand of a `&&` whose left is
/// false is never needed by `A`, but every constant is computed before
/// tick 0 (question 351, rulings ▸ Fifty-first round 1), so `B`'s fault
/// stops the run there. (This probe once asserted the run went on, as
/// option (a) built it until the ruling.)
#[test]
fn f2_a_constant_behind_a_false_and_still_stops_the_run_before_tick_0() {
    let src = "fn zero() -> u8 {
  return 0
}
let B: u8 = 10 / zero()
let A: bool = false && B > 1
var x: u8 = 0
scene S {
  if A {
    x = 1
  } else {
    x = 2
  }
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(RunError::Debug {
            tick: 0,
            check: ldh_interp::DebugCheck::DivisionByZero,
        }) => {}
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// A constant whose value is a `fn` of itself is a typed cycle.
#[test]
fn c_a_constant_cycle_through_a_fn_is_a_typed_limit() {
    let src = "fn f() -> u8 {
  return K + 1
}
let K: u8 = f()
var x: u8 = 0
scene S {
  x = K
  loop { yield }
}
start S
";
    // `ldh check` refuses it since leaf `RZoSi3` (D-RECURSION): run past it.
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    crate::support::not_run(&files, "D-RECURSION");
}

/// A constant read first inside a `fn` called in a loop: one value each
/// read.
#[test]
fn c_a_constant_read_first_in_a_fn_reads_each_time() {
    let src = "let T: u8 = 5
let N: u8 = T + T + 1
fn at(i: u8) -> u8 {
  return T + N + i
}
var x: u8 = 0
scene S {
  for i in 0..3 {
    x += at(i)
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "x"), [16 * 3 + 3]);
}

/// Constants in a second file, one naming another there, read from the
/// first file's scene and from a `fn` in the first file: the file swap
/// keys each definition's resolutions by its own file.
#[test]
fn c_constants_across_two_files() {
    let a = format!(
        "{HEAD}fn twice() -> i8 {{\n  return K + K\n}}\nvar x: i8 = 0\nvar y: i8 = 0\nscene S {{\n  x = K\n  y = twice()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let b = "let K: i8 = J + 1\nlet J: i8 = L + L\nlet L: i8 = 3\n";
    let files = vec![
        ldh_syntax::check("a.ldh", &a),
        ldh_syntax::check("b.ldh", b),
    ];
    for f in &files {
        assert!(f.errors().is_empty(), "{:?}", f.errors());
    }
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "x"), [7]);
    assert_eq!(var(&r, "y"), [14]);
}

/// The checker refuses every constant whose value could change between
/// reads (so caching the first read is sound): a `var`, `ticks`, `rand`,
/// and the same through a `fn`.
#[test]
fn c_the_checker_refuses_constants_that_vary() {
    for init in ["g", "ticks as u8", "rand(0, 9)", "rg()", "rr()", "tk()"] {
        let src = format!(
            "var g: u8 = 1\nfn rg() -> u8 {{\n  return g\n}}\nfn rr() -> u8 {{\n  return rand(0, 9)\n}}\nfn tk() -> u8 {{\n  return ticks as u8\n}}\nlet K: u8 = {init}\nvar x: u8 = 0\nscene S {{\n  x = K\n  loop {{ yield }}\n}}\nstart S\n"
        );
        assert!(!checks_clean(&src), "accepted: let K: u8 = {init}");
    }
}

// ---- The split: control flow across forms ----

/// `return` from a `for` inside a `race` inside a `while`, in a handler:
/// the handler ends, the race's `finally` runs once.
#[test]
fn split_a_return_from_for_in_race_in_while() {
    let src = "var a: u8 = 0
var fin: u8 = 0
var after: u8 = 0
scene S {
  on press a {
    while true {
      race {
        for i in 0..5 {
          a += 1
          if i == 2 {
            return
          }
        }
        wait 9
      } with {
        wait 9
      } finally {
        fin += 1
      }
    }
    after = 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "a"), [0, 3, 3]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// `break` out of a `for` inside a race branch inside a `loop`, then
/// `continue` in a `repeat` around a `suspend others`: each reaches its
/// own loop, the suspension released at each `continue`.
#[test]
fn split_continue_in_repeat_under_suspend_releases() {
    let src = "var n: u8 = 0
var m: u8 = 0
actor P 8x8 {
  loop {
    yield
    m += 1
  }
}
scene S {
  spawn P
  yield
  repeat 3 {
    suspend others {
      n += 1
      continue
    }
  }
  loop { yield }
}
start S
";
    let r = records(src, 4, &[]);
    assert_eq!(var(&r, "n"), [0, 3, 3, 3]);
    assert_eq!(var(&r, "m"), [0, 0, 1, 2]);
}

/// A `wait` inside nested blocks of a loop body resumes at the next
/// statement across ticks, and each iteration's block locals are gone.
#[test]
fn split_a_wait_in_nested_blocks_resumes_in_place() {
    let src = "var x: u8 = 0
var y: u8 = 0
scene S {
  repeat 2 {
    let k: u8 = x + 1
    if true {
      if k > 0 {
        wait 2
        x = k
      }
      y += k
    }
  }
  loop { yield }
}
start S
";
    let r = records(src, 6, &[]);
    assert_eq!(var(&r, "x"), [0, 0, 1, 1, 2, 2]);
    assert_eq!(var(&r, "y"), [0, 0, 1, 1, 3, 3]);
    assert_eq!(r[1].at["S"]["main"], "wait");
}

/// `goto` from a proc called from a handler stops the handler there.
#[test]
fn split_goto_from_a_proc_in_a_handler() {
    let src = "var after: u8 = 0
proc go() {
  goto T
}
scene S {
  on press a {
    go()
    after = 1
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(r[2].scene, "T");
}

/// A trail that calls a proc and then waits: its resume point is the wait,
/// never a statement of the proc's body.
#[test]
fn split_a_procs_statements_are_never_the_resume_point() {
    let src = "var x: u8 = 0
proc bump() {
  x += 1
  x += 1
}
scene S {
  loop {
    bump()
    yield
  }
}
start S
";
    let r = records(src, 3, &[]);
    assert_eq!(var(&r, "x"), [2, 4, 6]);
    for t in &r {
        assert_eq!(t.at["S"]["main"], "yield");
    }
}

/// A handler whose last statement calls a proc: its resume point stays the
/// call (`pcall`) after it ends, never the proc's own `set`, so
/// `Running::Body` is observable (no other test fails without it).
#[test]
fn split_a_handler_ending_in_a_proc_call_keeps_pcall_as_its_point() {
    let src = "var x: u8 = 0
proc bump() {
  x += 1
}
scene S {
  on press a {
    bump()
  }
  loop { yield }
}
start S
";
    let r = records(src, 2, &[(1, &[A])]);
    assert_eq!(var(&r, "x"), [0, 1]);
    assert_eq!(r[1].at["S"].get("h0").map(String::as_str), Some("pcall"));
}

/// A proc's `suspend others` that must wait to issue, because a handler
/// the caller's own `emit` entered issued first this turn: the proc would
/// wait, which a proc never does (04 ▸ 4). A run-time debug check
/// (question 350 (b), rulings ▸ Seventy-third round 8; it was a typed
/// Unsupported).
#[test]
fn split_a_procs_suspend_that_must_wait_to_issue_is_a_debug_check() {
    let src = "var n: u8 = 0
proc hold() {
  suspend others {
    n += 1
  }
}
actor H 8x8 {
  on boom {
    suspend others {
      wait 3
    }
  }
  loop { yield }
}
scene S {
  spawn H
  yield
  emit boom
  hold()
  loop { yield }
}
start S
";
    match outcome(src, 3, &[]) {
        Err(RunError::Debug {
            tick: 1,
            check: ldh_interp::DebugCheck::ProcSuspendWaits,
        }) => {}
        other => panic!("{:?}", other.map(|r| var(&r, "n"))),
    }
}

/// `goto` to the running scene: the old actors are freed, the defaults run
/// again with the pools empty, and the script starts over.
#[test]
fn split_a_goto_to_the_same_scene_restarts_it() {
    let src = "var starts: u8 = 0
proc bump() -> u8 {
  starts += 1
  return starts
}
pool fs: F[2]
actor F 8x8 {
  loop { yield }
}
scene S {
  k: u8 = bump()
  spawn F in fs
  yield
  goto S
}
start S
";
    let r = records(src, 4, &[]);
    assert_eq!(var(&r, "starts"), [1, 2, 2, 3]);
    let pools: Vec<u32> = r.iter().map(|t| t.pools["fs"]).collect();
    assert_eq!(pools, [1, 0, 1, 0]);
}

/// `every 1` fires each tick from the owner's second, `every 3` every
/// third tick.
#[test]
fn split_every_counts() {
    let src = "var a: u8 = 0
var b: u8 = 0
scene S {
  every 1 {
    a += 1
  }
  every 3 {
    b += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 7, &[]);
    assert_eq!(var(&r, "a"), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(var(&r, "b"), [0, 0, 0, 1, 1, 1, 2]);
}

// ---- left_chain ----

/// `a && b && c` evaluates no operand past the first false one, and `||`
/// likewise past the first true one: a division by zero there would stop.
#[test]
fn lc_short_circuit_in_a_left_chain() {
    let src = "var x: u8 = 0
var z: u8 = 0
var r1: bool = true
var r2: bool = false
scene S {
  r1 = x > 0 && 10 / z > 1 && 10 / z > 2
  r2 = x == 0 || 10 / z > 1 || 10 / z > 2
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "r1"), [0]);
    assert_eq!(var(&r, "r2"), [1]);
}

/// Mixed precedence and left association: `a - b - c`, `a + b * c - d`.
#[test]
fn lc_mixed_operators_associate_as_parsed() {
    let src = "var a: i8 = 20
var x: i8 = 0
var y: i8 = 0
var w: i8 = 0
scene S {
  x = a - 5 - 3 - 2
  y = a + 2 * 3 - 4 / 2
  w = (a - 5) - (3 - 2) * 2 + 1
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "x"), [10]);
    assert_eq!(var(&r, "y"), [24]);
    assert_eq!(var(&r, "w"), [14]);
}

/// A 1,000-term sum in a deep call chain: the left chain stacks one level.
#[test]
fn lc_a_long_sum_runs() {
    let mut sum = String::from("1");
    for _ in 1..1000 {
        sum.push_str(" + 1");
    }
    let src = format!(
        "var x: u16 = 0
scene S {{
  x = {sum}
  loop {{ yield }}
}}
start S
"
    );
    assert_eq!(var(&records(&src, 1, &[]), "x"), [1000]);
}

// ---- Depth guard ----

fn runs_or_stops_at_the_guard(body: &str, ticks: u32, keys: &[(u32, &[Button])]) {
    match outcome(body, ticks, keys) {
        Ok(_)
        | Err(RunError::Limit {
            limit: ldh_interp::Limit::Depth,
            ..
        }) => {}
        Err(RunError::Unsupported(u)) if u.what == "a read of this name" => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// `races` races nested in first branches, each with a `finally`; the
/// innermost `finally` evaluates `deep`. With `kill`, an actor holds them
/// and the scene kills it at tick 2, so phase 5 aborts them from the top
/// level; without, a sibling branch's `goto` aborts them inside the trail.
fn nested_abort(races: usize, deep: &str, kill: bool) -> String {
    let mut body = String::from("wait 50");
    for k in 0..races {
        let fin = if k == 0 {
            format!("x = {deep}")
        } else {
            String::from("x = 1")
        };
        body = format!("race {{\n{body}\n}} with {{\nwait 60\n}} finally {{\n{fin}\n}}");
    }
    let head = "fn g(v: i8) -> i8 {\n  return v\n}\nvar v: i8 = 0\nvar x: i8 = 0\n";
    if kill {
        format!(
            "{head}pool es: E[1]\nactor E 8x8 {{\n{body}\n}}\nscene S {{\n  spawn E in es\n  wait 2\n  for e in es {{\n    kill e\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    } else {
        format!(
            "{head}scene S {{\n  race {{\n{body}\n  }} with {{\n    wait 1\n    goto T\n  }}\n  loop {{ yield }}\n}}\nscene T {{\n  loop {{ yield }}\n}}\nstart S\n"
        )
    }
}

/// Whether `body` (after the head) parses and checks with no error.
fn checks_clean(body: &str) -> bool {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    if !parse.errors().is_empty() {
        return false;
    }
    !crate::support::check(&[parse])
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error)
}

/// The deepest `g(…)` nesting the checker accepts in the innermost
/// `finally` of `races` nested races.
fn deepest_abort(races: usize, kill: bool) -> String {
    (0..=255)
        .rev()
        .map(|n| {
            let deep = format!("{}v{}", "g(".repeat(n), ")".repeat(n));
            nested_abort(races, &deep, kill)
        })
        .find(|src| checks_clean(src))
        .expect("some depth checks clean")
}

/// The abort inside the trail: run alone, an overflow aborts the binary.
#[test]
#[ignore = "pre-release: about 0.9 s alone; a depth probe; races tests keep aborts warm"]
fn prerelease_depth_an_abort_of_nested_races_with_a_deep_finally() {
    for races in [10, 40, 80, 120] {
        runs_or_stops_at_the_guard(&deepest_abort(races, false), 3, &[]);
    }
}

/// Phase 5's abort of a killed actor's nested races, from the top level.
#[test]
#[ignore = "pre-release: about 1 s alone; a depth probe; races tests keep aborts warm"]
fn prerelease_depth_a_phase5_abort_of_nested_races_with_a_deep_finally() {
    for races in [10, 40, 80, 120] {
        runs_or_stops_at_the_guard(&deepest_abort(races, true), 4, &[]);
    }
}

/// `n` constants, each the value of a `fn` that reads the next one, so
/// each first read recurses through `constant`, `settle` and
/// `evaluate_constant`, which charge nothing of their own (depth.rs).
fn const_fn_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "let K{i}: u8 = f{i}()\nfn f{i}() -> u8 {{\n  return K{}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "let K{n}: u8 = 1\nvar x: u8 = 0\nscene S {{\n  x = K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

#[test]
#[ignore = "pre-release: about 1 s alone; a depth probe; rv25 and rv22 limits keep constant chains warm"]
fn prerelease_depth_a_chain_of_constants_through_fns() {
    for n in [100, 400, 1500] {
        runs_or_stops_at_the_guard(&const_fn_chain(n), 1, &[]);
    }
}

/// A short such chain runs.
#[test]
fn depth_a_short_chain_of_constants_through_fns_runs() {
    assert_eq!(var(&records(&const_fn_chain(20), 1, &[]), "x"), [1]);
}

/// depth.rs's figures: a chain of `fn`s, each returning the next one's
/// call, runs at 150 levels (the guard is near 160), and a chain of procs
/// called as statements at 180 (near 189), from a scene's script.
#[test]
fn depth_the_documented_chains_run_below_their_figures() {
    let mut fns = String::new();
    for i in 0..150 {
        fns.push_str(&format!("fn f{i}() -> u8 {{\n  return f{}()\n}}\n", i + 1));
    }
    fns.push_str("fn f150() -> u8 {\n  return 7\n}\n");
    let src =
        format!("{fns}var x: u8 = 0\nscene S {{\n  x = f0()\n  loop {{ yield }}\n}}\nstart S\n");
    assert_eq!(var(&records(&src, 1, &[]), "x"), [7]);

    let mut procs = String::new();
    for i in 0..180 {
        procs.push_str(&format!("proc p{i}() {{\n  p{}()\n}}\n", i + 1));
    }
    procs.push_str("proc p180() {\n  x = 9\n}\n");
    let src =
        format!("var x: u8 = 0\n{procs}scene S {{\n  p0()\n  loop {{ yield }}\n}}\nstart S\n");
    assert_eq!(var(&records(&src, 1, &[]), "x"), [9]);
}
