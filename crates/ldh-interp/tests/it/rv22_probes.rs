//! Review rv22's probes of ldh-interp's first half (8a7e1b3). Each asserts
//! what design part 04 says should happen; an ignored one fails today and
//! names its finding. Every program here passes `ldh check`.

use ldh_interp::RunError;
use ldh_ir::Button::{self, A, B};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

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

/// A frozen actor that counts its unfrozen ticks in `n`.
const COUNTER: &str = "var n: u8 = 0
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
";

/// 04 ▸ 5: nested suspensions union, so the outer one holds until its own
/// body ends (tick 7); P first runs then and counts from tick 8.
#[test]
#[ignore = "rv22: an inner `suspend others` in the issuer's own body ends the outer suspension"]
fn a_nested_suspend_keeps_the_outer_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  spawn P
  suspend others {{
    suspend others {{
      wait 2
    }}
    wait 5
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 10, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 0, 0, 0, 1, 2]);
}

/// 04 ▸ 5: the freeze ends at the statement that leaves the body; a `break`
/// out of it in tick 2 lets P run from tick 2.
#[test]
#[ignore = "rv22: a `break` out of a `suspend others` body leaves the scene frozen for good"]
fn a_break_out_of_a_suspend_body_ends_the_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  spawn P
  loop {{
    suspend others {{
      wait 2
      break
    }}
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 6, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 2, 3]);
}

/// 04 ▸ 4: a race's losing branch is aborted; a suspension in it is a body
/// that no longer runs, so it ends when the race ends (tick 3).
#[test]
#[ignore = "rv22: a race whose losing branch is inside `suspend others` leaves the scene frozen for good"]
fn a_lost_branch_ends_its_suspension() {
    let src = format!(
        "{COUNTER}var f: u8 = 0
scene S {{
  spawn P
  race {{
    suspend others {{
      wait 50
    }}
  }} with {{
    wait 3
  }} finally {{
    f += 1
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 6, &[]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1, 1]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 2]);
}

/// A `break` in a race branch leaves the loop around the race; the race
/// is aborted on the way out (04 ▸ 4), so `k += 1` never runs.
#[test]
#[ignore = "rv22: a `break` in a race branch is lost: the branch just ends, and the loop goes on"]
fn a_break_in_a_race_branch_leaves_the_enclosing_loop() {
    let src = "var n: u8 = 0
var k: u8 = 0
scene S {
  loop {
    race {
      wait 2
      break
    } with {
      wait 5
    }
    k += 1
  }
  loop {
    yield
    n += 1
  }
}
start S
";
    let r = records(src, 6, &[]);
    assert_eq!(var(&r, "k"), [0; 6]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 2, 3]);
}

/// 04 ▸ 4: `finally` runs at abort or normal completion; a `return` that
/// leaves the race from a branch aborts it.
#[test]
#[ignore = "rv22: a `return` in a race branch skips the race's `finally`"]
fn a_return_in_a_race_branch_runs_the_finally() {
    let src = "var f: u8 = 0
var g: u8 = 0
scene S {
  on press a {
    race {
      wait press b
      return
    } with {
      wait 50
    } finally {
      f += 1
    }
    g += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 5, &[(1, &[A]), (2, &[]), (3, &[B]), (4, &[])]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1]);
    assert_eq!(var(&r, "g"), [0; 5]);
}

/// 04 ▸ 3: a `when` guard on another trigger is a level test. With `ok`
/// true, `on press a when ok` enters on the press.
#[test]
fn a_guarded_press_handler_enters_when_its_guard_holds() {
    let src = "var n: u8 = 0
var ok: bool = true
scene S {
  on press a when ok {
    n += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 1, 1]);
}

/// 04 ▸ 3: the guard of `on ping(x) when x > 3` is tested at each entry,
/// so of `emit ping(2)` and `emit ping(5)` only the second enters.
#[test]
#[ignore = "rv22: `emit` ignores a handler's `when` guard"]
fn an_emit_tests_the_handlers_guard() {
    let src = "var h: u8 = 0
scene S {
  on ping(x) when x > 3 {
    h += 1
  }
  on press b {
    emit ping(2)
    emit ping(5)
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[B]), (2, &[])]);
    assert_eq!(var(&r, "h"), [0, 1, 1]);
}

/// 03 ▸ Callables: a top-level `proc` runs in its caller's owner, so a
/// bare `kill` in it kills the caller's actor, which then runs nothing
/// more (04 ▸ 3).
#[test]
#[ignore = "rv22: a bare `kill` inside a `proc` stops the run with Unsupported"]
fn a_kill_in_a_proc_kills_the_callers_actor() {
    let src = format!(
        "{COUNTER}proc die() {{
  kill
}}
actor Q 8x8 {{
  on press a {{
    die()
  }}
  loop {{ yield }}
}}
scene S {{
  spawn Q
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 4, &[(2, &[A]), (3, &[])]);
    assert!(r[1].actors.iter().any(|a| a.kind == "Q"));
    assert!(!r[2].actors.iter().any(|a| a.kind == "Q"));
}

/// `every 0` passes `ldh check`; whatever it means, the run must not panic
/// (it underflows phase 2's countdown today).
#[test]
#[ignore = "rv22: `every 0` passes the checker and panics phase 2's countdown"]
fn every_zero_does_not_panic() {
    let src = "var n: u8 = 0
scene S {
  every 0 {
    n += 1
  }
  loop { yield }
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 3, &[]));
    assert!(out.is_ok(), "the run panicked");
}

/// 04 ▸ 6: on literals alone an operation is exact; a product past i64
/// must not panic the host (it overflows `fold` today).
#[test]
#[ignore = "rv22: a literal product past i64 panics `fold` with an overflow"]
fn a_huge_literal_product_does_not_panic() {
    let src = "var big: bool = false
scene S {
  big = 3000000000 * 3000000000 * 3000000000 > 0
  loop { yield }
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 1, &[]));
    assert!(out.is_ok(), "the run panicked");
}

/// 04 ▸ 6: an integer literal takes its context's type; 256 does not fit
/// the `u8` beside it, and `w < 256` is true for every `u8`. Wrapping the
/// literal to 0 makes it false.
#[test]
#[ignore = "rv22: a literal compared with a narrower operand wraps into its type (`w < 256` is false)"]
fn a_comparison_with_a_literal_past_the_type_is_exact() {
    let src = "var w: u8 = 7
var lt: bool = false
scene S {
  lt = w < 256
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "lt"), [1]);
}

/// 03 ▸ Optional references: a reference to a killed slot reads as `none`.
/// F kills itself on its first turn (tick 1), so in tick 3 `prev == none`
/// holds and `let … else` takes its `else`.
#[test]
#[ignore = "rv22: a reference to a freed slot compares unequal to `none` and passes `let … else`"]
fn a_reference_to_a_freed_slot_reads_as_none() {
    let src = "var y: u8 = 0
var z: u8 = 0
var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  kill
}
scene S {
  prev: F? = none
  prev = spawn F
  wait 3
  if prev == none { y = 1 }
  if prev != none { z = 1 }
  let s = prev else {
    e = 9
    loop { yield }
  }
  e = s.hp
  loop { yield }
}
start S
";
    let r = records(src, 5, &[]);
    assert_eq!(var(&r, "y")[4], 1);
    assert_eq!(var(&r, "z")[4], 0);
    assert_eq!(var(&r, "e")[4], 9);
}

/// 03 ▸ Actor references: the generation is 8 bits and wraps after 256
/// reuses of a slot, and "the interpreter's debug check reports a wrapped
/// generation". `prev` holds generation 0; the 256th respawn of F's slot is
/// generation 0 again, and reading through `prev` then must not reach the
/// new actor silently.
#[test]
#[ignore = "rv22: a generation that wraps after 256 reuses makes a stale reference live again, with no debug check"]
fn a_wrapped_generation_is_reported() {
    let src = "var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  kill
}
scene S {
  prev: F? = none
  prev = spawn F
  repeat 256 {
    wait 2
    spawn F
  }
  let s = prev else {
    e = 9
    loop { yield }
  }
  e = s.hp
  loop { yield }
}
start S
";
    match outcome(src, 515, &[]) {
        Err(RunError::Debug { .. }) => {}
        Ok(r) => assert_eq!(var(&r, "e")[514], 9, "read through a wrapped generation"),
        Err(e) => panic!("{e:?}"),
    }
}

/// `for i in a..b` with a `u8` `a` and a `u16` `b` visits 254 to 257, and
/// `last = i` stores 257; stepping in `a`'s type wraps 256 to 0.
#[test]
#[ignore = "rv22: a typed range steps in its lower bound's type, so `u8`..`u16` wraps past 255"]
fn a_range_of_mixed_widths_steps_in_the_common_type() {
    let src = "var a: u8 = 254
var b: u16 = 258
var last: u16 = 0
scene S {
  for i in a..b {
    last = i
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "last"), [257]);
}

/// 04 ▸ 6: a `v2` with a scalar divides each component by the scalar
/// rows; `64 / p` (which `ldh check` accepts) is `(64 / 4, 64 / 8)`, not
/// `p / 64`.
#[test]
#[ignore = "rv22: `scalar / v2` computes `v2 / scalar` (operands swapped)"]
fn a_scalar_over_a_v2_keeps_its_operand_order() {
    let src = "var p: v2 = (4, 8)
var q: v2 = (0, 0)
scene S {
  q = 64 / p
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((r[0].vars["q.x"], r[0].vars["q.y"]), (16 << 8, 8 << 8));
}

/// 04 ▸ 5: of two `suspend others` issuers in one tick one wins and the
/// other's suspension begins when the first's ends; neither is lost. Here
/// Q's handler, entered by the scene's `emit` in tick 1, suspends to tick
/// 5, and the scene's handler then suspends to tick 3. Whichever wins, P
/// (last in the walk) is frozen through tick 4.
#[test]
#[ignore = "rv22: a second `suspend others` overwrites the one in force, which is then lost"]
fn a_second_issuer_does_not_drop_the_first_suspension() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  on go {
    suspend others {
      wait 4
    }
  }
  loop { yield }
}
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
scene S {
  on press a {
    emit go
    suspend others {
      wait 2
    }
  }
  spawn Q
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 6, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n")[..5], [0; 5]);
}

/// `if let` is on the list the interpreter refuses; it must either refuse
/// it or run it right, never half-run it.
#[test]
fn an_if_let_is_refused_or_run_right() {
    let src = "var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
}
scene S {
  prev: F? = none
  prev = spawn F
  if let f = prev {
    e = f.hp
  }
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(RunError::Unsupported(_)) => {}
        Ok(r) => assert_eq!(var(&r, "e"), [1]),
        Err(e) => panic!("{e:?}"),
    }
}

/// 04 ▸ 6: `floor`, `ceil` and `round` take `fx`/`px`; a fixed-point
/// literal argument is an `fx` (`ldh check` accepts it), so the call runs.
#[test]
#[ignore = "rv22: `floor`/`ceil`/`round`/`abs`/`sign` of a literal stop with Unsupported"]
fn rounding_a_literal_runs() {
    let src = "var x: fx = 0.0
var s: i8 = 0
scene S {
  x = floor(1.5)
  s = sign(0.5)
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "x"), var(&r, "s")), (vec![256], vec![1]));
}

/// A `wait` whose count is a `u32` near its maximum (which `ldh check`
/// accepts) must not overflow the tick arithmetic.
#[test]
#[ignore = "rv22: `wait d` with a large `u32` count overflows `since + count` and panics"]
fn a_huge_wait_does_not_panic() {
    let src = "var d: u32 = 4294967295
scene S {
  yield
  wait d
  loop { yield }
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 3, &[]));
    assert!(out.is_ok(), "the run panicked");
}

/// `wait m` with an `i8` of -1 passes `ldh check`; the run must not panic
/// (a refusal or a debug check would do).
#[test]
#[ignore = "rv22: `wait m` with a negative count wraps to a huge `u32` and panics"]
fn a_negative_wait_does_not_panic() {
    let src = "var m: i8 = -1
scene S {
  yield
  wait m
  loop { yield }
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 3, &[]));
    assert!(out.is_ok(), "the run panicked");
}

/// A kind's field default that names another of its fields reads the new
/// actor's field, never the spawner's field of the same name: F's `b` is
/// `a + 1` = 4, though the spawning scene has an `a` of 9.
#[test]
#[ignore = "rv22: a field default naming a sibling field reads the spawner's field of that name"]
fn a_field_default_reads_its_own_actors_field() {
    let src = "var out: u8 = 0
actor F 8x8 {
  a: u8 = 3
  b: u8 = a + 1
  out = b
}
scene S {
  a: u8 = 9
  spawn F
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 3, &[]), "out")[2], 4);
}

/// 04 ▸ 4: an aborted statement's `finally` runs; a nested race's
/// `finally` inside the losing branch can read that branch's locals.
#[test]
#[ignore = "rv22: a losing branch's nested `finally` runs without the branch's locals (Unsupported)"]
fn a_lost_branchs_nested_finally_sees_its_locals() {
    let src = "var f: u8 = 0
scene S {
  race {
    let q: u8 = 7
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f = q
    }
  } with {
    wait 3
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 5, &[]), "f"), [0, 0, 0, 7, 7]);
}

/// The same when phase 5 aborts the trails of a killed actor.
#[test]
#[ignore = "rv22: a killed actor's nested `finally` runs without its branch's locals (Unsupported)"]
fn a_killed_actors_nested_finally_sees_its_locals() {
    let src = "var f: u8 = 0
actor K 8x8 {
  on press a { kill }
  race {
    let q: u8 = 7
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f = q
    }
  } with {
    wait 70
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";
    assert_eq!(
        var(&records(src, 4, &[(2, &[A]), (3, &[])]), "f"),
        [0, 0, 7, 7]
    );
}

/// `on ping { emit ping }` in every slot of a pool passes `ldh check` (04 ▸
/// 3's compile-time depth bound, ruling 2, is not built). Each entry's
/// `emit` re-walks every owner and re-enters each slot that has finished,
/// so one `emit` makes a(k) = k·a(k-1) + 1 entries for k slots, factorial
/// growth: 1,956 for 6, about 1.3 billion for 12. At 12 and at 60 slots
/// the run was still going after 180 s, since the interpreter's step bound
/// is per trail run, not per tick. This test pins the growth; the finding
/// is in the report.
#[test]
fn a_self_emitting_pool_handler_enters_exponentially_often() {
    let entries = |k: usize| {
        let src = format!(
            "var n: u32 = 0
pool ps: P[{k}]
actor P 8x8 {{
  on ping {{
    n += 1
    emit ping
  }}
  loop {{ yield }}
}}
scene S {{
  on press a {{ emit ping }}
  repeat {k} {{
    spawn P in ps
  }}
  loop {{ yield }}
}}
start S
"
        );
        var(&records(&src, 2, &[(1, &[A])]), "n")[1]
    };
    let got: Vec<i64> = (1..=6).map(entries).collect();
    assert_eq!(got, [1, 4, 15, 64, 325, 1956]);
}

/// The largest `n` for which `make(n)` parses and checks with no error.
fn deepest_clean(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| {
        let parse = ldh_syntax::check("t.ldh", &make(n));
        parse.errors().is_empty()
            && !ldh_check::check(&[parse])
                .diagnostics
                .iter()
                .any(|d| d.severity == ldh_diag::Severity::Error)
    };
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A scene that evaluates `expr` into `x` (an `i8`) once.
fn expr_program(expr: &str) -> String {
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar a: i8 = 1\nvar x: i8 = 0\nscene S {{\n  x = {expr}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// Runs the deepest `make(n)` that checks clean, on the test harness's
/// 2 MiB thread stack; gives that depth. An overflow aborts the binary, so
/// run each probe that calls this alone with `--exact`.
fn run_deepest(make: &dyn Fn(usize) -> String) -> usize {
    let n = deepest_clean(make);
    // Printed first, since an overflow aborts before any assertion.
    eprintln!("depth {n}");
    let files = parse_clean("t.ldh", &make(n));
    run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{n}: {e:?}"));
    n
}

#[test]
#[ignore = "rv22: nested calls `ldh check` accepts overflow the interpreter's stack"]
fn the_deepest_checked_nested_calls_run() {
    run_deepest(&|n| expr_program(&format!("{}a{}", "g(".repeat(n), ")".repeat(n))));
}

#[test]
#[ignore = "rv22: a left-nested sum `ldh check` accepts overflows the interpreter's stack"]
fn the_deepest_checked_sum_runs() {
    run_deepest(&|n| expr_program(&format!("a{}", " + a".repeat(n))));
}

#[test]
#[ignore = "rv22: nested parentheses `ldh check` accepts overflow the interpreter's stack"]
fn the_deepest_checked_parens_run() {
    run_deepest(&|n| expr_program(&format!("{}a{}", "(".repeat(n), ")".repeat(n))));
}

#[test]
#[ignore = "rv22: nested unary minus `ldh check` accepts overflows the interpreter's stack"]
fn the_deepest_checked_negations_run() {
    run_deepest(&|n| expr_program(&format!("{}a", "-".repeat(n))));
}

/// 04 ▸ 6: `as` is checked in the interpreter unless `as!`; -1 does not
/// fit a `u8`. A literal operand is converted unchecked today.
#[test]
#[ignore = "rv22: a checked `as` of a literal value never fires Narrowing (`(0 - 1) as u8` is 255)"]
fn a_checked_as_of_a_negative_literal_fires() {
    let src = "var c: u8 = 0
scene S {
  c = (0 - 1) as u8
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(RunError::Debug { tick: 0, .. }) => {}
        other => panic!("expected a debug check, got {other:?}"),
    }
}
