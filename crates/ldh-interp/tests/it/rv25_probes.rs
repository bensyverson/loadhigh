//! Review rv25's probes of the rv22 fixes (6528550) and of rv22's five
//! suspected items. Every program here passes `ldh check`. A probe marked
//! `#[ignore = "rv25 F<n>: …"]` shows a finding and is red when run with
//! `--ignored`; the others pin behavior found sound, or the behavior built
//! where 04 is silent (named `s<n>_…`, each a design question in the
//! review's report).

use ldh_interp::{Limit, RunError};
use ldh_ir::Button::A;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[ldh_ir::Button])],
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys))
}

fn records(body: &str, ticks: u32, keys: &[(u32, &[ldh_ir::Button])]) -> Vec<TraceRecord> {
    outcome(body, ticks, keys).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

/// S1: E's press handler emits `boom`, and E's own `on boom` kills E. 04 ▸
/// 3 said a slot killed this tick runs nothing more, but not whether a
/// trail mid-turn (the emitter) stops. Built first: the emitter finished
/// its turn (`after = 1` ran). Built now, provisionally (question 320,
/// option (b), with rulings ▸ Forty-ninth round 8): the emitter stops when
/// the `emit` returns, so `after` stays 0.
#[test]
fn s1_an_emitter_whose_slot_is_killed_by_its_emit_stops_when_it_returns() {
    let src = "var after: u8 = 0
actor E 8x8 {
  on press a {
    emit boom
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
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// S2: a `wait z` with `z` 0 at run time. Built first as a `yield`; ruled
/// a debug check (question 321 (c), rulings ▸ Fiftieth round 2), as
/// D-WAIT-ZERO refuses a constant 0 and 05-kernel-shmup.md said.
#[test]
fn s2_a_runtime_wait_of_zero_is_a_debug_check() {
    let src = "var z: u8 = 0
var k: u8 = 0
scene S {
  wait z
  k = 1
  loop { yield }
}
start S
";
    match outcome(src, 3, &[]) {
        Err(RunError::Debug {
            tick: 0,
            check: ldh_interp::DebugCheck::WaitZero,
        }) => {}
        other => panic!("{:?}", other.map(|r| var(&r, "k"))),
    }
}

/// S3: P's `every 3` (P live from tick 1) is due in tick 4. The scene
/// issues `suspend others` in tick 4's phase 3, after phase 2 counted P's
/// timer to 0; P is frozen at its turn. Built first: the firing was
/// dropped, so P next fired in tick 8. Ruled delayed (question 322 (b),
/// rulings ▸ Fiftieth round 3): it runs at P's first unfrozen turn, tick 5
/// (the body ends in the scene's turn, before P's), and the timer, reset
/// in tick 4 and not counted in tick 5, next fires in tick 8.
#[test]
fn s3_an_every_due_in_a_tick_frozen_after_phase_2_is_delayed() {
    let src = "var n: u8 = 0
actor P 8x8 {
  every 3 {
    n += 1
  }
  loop { yield }
}
scene S {
  spawn P
  wait 4
  suspend others {
    wait 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 10, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 1, 1, 1, 2, 2]);
}

/// Question 244 (c), built in scheduler.rs ▸ logic and covered by no rv22
/// or earlier test (removing the `frozen` test from phase 2 left all 116
/// green): P's `every 2` does not count while the scene's suspension is in
/// force at phase 2's start (ticks 1 to 4), so it first fires in tick 7,
/// not 5.
#[test]
fn a_timer_frozen_at_phase_2_does_not_count() {
    let src = "var n: u8 = 0
actor P 8x8 {
  every 2 {
    n += 1
  }
  loop { yield }
}
scene S {
  spawn P
  suspend others {
    wait 4
  }
  loop { yield }
}
start S
";
    let r = records(src, 9, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 0, 0, 1, 1]);
}

/// S4: a `break` out of a `for` leaves the binder in the locals until the
/// enclosing block ends; a later local of the same name is innermost, so
/// it is the one read.
#[test]
fn s4_a_name_bound_after_a_broken_for_reads_its_own_value() {
    let src = "var out: u8 = 0
var seen: u8 = 0
scene S {
  for i in 0..5 {
    seen = i
    if i == 2 {
      break
    }
  }
  let i: u8 = 9
  out = i
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "seen"), [2]);
    assert_eq!(var(&r, "out"), [9]);
}

/// As [`outcome`], for a program `ldh check` refuses with the one error
/// `code` since leaf `RZoSi3`: run past the checker.
fn refused(body: &str, ticks: u32, code: &str) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    crate::support::run_refused(&files, &input(ticks, &[]), code)
}

/// Whether `body` (after the head) parses and checks with no error, without
/// running it.
fn checks_clean(body: &str) -> bool {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    if !parse.errors().is_empty() {
        return false;
    }
    let files = vec![parse];
    !ldh_check::check(&files)
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error)
}

/// A scene whose press handler starts a chain of `levels` nested `emit`s,
/// the last handler summing `terms + 1` terms.
fn emit_chain(levels: usize, terms: usize) -> String {
    let mut handlers = String::new();
    for i in 0..levels {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    let sum = format!("v{}", " + v".repeat(terms));
    handlers.push_str(&format!("  on e{levels} {{\n    x = {sum}\n  }}\n"));
    format!(
        "var v: i8 = 0\nvar x: i8 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The programs F1 runs pass `ldh check`.
#[test]
fn the_emit_chain_programs_check_clean() {
    assert!(checks_clean(&emit_chain(63, 300)));
    assert!(checks_clean(&emit_chain(20, 1000)));
}

/// F1: an `emit` level stacks `emit`, `enter`, `resume`, `run` and `stmt`
/// (about 25 KB in a debug build) and the depth guard charges none of it,
/// so 63 nested `emit`s (EMIT_DEPTH allows 64) then a 301-term sum, or 20
/// then a 1,001-term sum, overflow the 2 MiB test thread: the binary
/// aborts. Must run or stop with a typed limit.
#[test]
fn an_emit_chain_then_a_sum_does_not_overflow() {
    for (levels, terms) in [(63, 300), (20, 1000)] {
        match outcome(&emit_chain(levels, terms), 2, &[(1, &[A])]) {
            Ok(_) | Err(RunError::Limit { .. }) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
}

/// 63 nested `emit`s with a short sum, and 15 with the long one, run.
#[test]
fn an_emit_chain_with_a_short_sum_runs() {
    for (levels, terms) in [(63, 100), (15, 1000)] {
        let r = outcome(&emit_chain(levels, terms), 2, &[(1, &[A])]).expect("the run");
        assert_eq!(var(&r, "x"), [0, 0]);
    }
}

/// `n` top-level constants, each naming the one before, and a scene
/// reading the last.
fn constant_chain(n: usize) -> String {
    let mut src = String::from("let C0: i8 = 1\n");
    for i in 1..n {
        src.push_str(&format!("let C{i}: i8 = C{}\n", i - 1));
    }
    src.push_str(&format!(
        "var x: i8 = 0\nscene S {{\n  x = C{}\n  loop {{ yield }}\n}}\nstart S\n",
        n - 1
    ));
    src
}

#[test]
fn the_constant_chain_programs_check_clean() {
    assert!(checks_clean(&constant_chain(1030)));
    assert!(checks_clean(&constant_chain(1500)));
}

/// A chain of 1,000 constants runs inside the guard.
#[test]
fn a_constant_chain_of_1000_runs() {
    let r = outcome(&constant_chain(1000), 1, &[]).expect("the run");
    assert_eq!(var(&r, "x"), [1]);
}

/// F2: each link of a constant chain stacks `eval`, `name_expr` and
/// `name` (eval.rs ▸ name, the `Def::Const` arm) and is charged only
/// EVAL_WEIGHT, 1,700 bytes; the frames take more, so 1,030 links overflow
/// before the guard's 1,040. Must run or stop with `Limit::Depth`.
#[test]
fn a_long_constant_chain_does_not_overflow() {
    match outcome(&constant_chain(1030), 1, &[]) {
        Ok(r) => assert_eq!(var(&r, "x"), [1]),
        Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// `n` top-level constants, each reading the one before twice.
fn doubling_constants(n: usize) -> String {
    let mut src = String::from("let D0: u8 = 1\n");
    for i in 1..n {
        src.push_str(&format!("let D{i}: u8 = D{0} & D{0}\n", i - 1));
    }
    src.push_str(&format!(
        "var x: u8 = 0\nscene S {{\n  x = D{}\n  loop {{ yield }}\n}}\nstart S\n",
        n - 1
    ));
    src
}

#[test]
fn the_doubling_constants_check_clean() {
    assert!(checks_clean(&doubling_constants(40)));
}

/// F3: a constant is evaluated afresh at every read (eval.rs ▸ name), so
/// reading `D39`, each `D` reading the one before twice, evaluates 2^39
/// expressions, and the step budget counts statements, not expressions:
/// the 42-line program runs for hours (12 constants took 16 ms, 20 took
/// 1.25 s). Must finish, or stop with a typed limit, within seconds.
#[test]
fn doubling_constants_finish_promptly() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = outcome(&doubling_constants(40), 1, &[]).map(|r| var(&r, "x"));
        let _ = tx.send(out);
    });
    match rx.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(Ok(x)) => assert_eq!(x, [1]),
        Ok(Err(RunError::Limit { .. })) => {}
        Ok(Err(e)) => panic!("{e:?}"),
        Err(_) => panic!("still running after 10 s"),
    }
}

/// An actor that counts its unfrozen ticks in `n`.
const COUNTER: &str = "var n: u8 = 0
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
";

/// A losing branch's suspension ends when another branch leaves the race
/// by `break` (race.rs ▸ race_turn's release on exit): P is frozen in
/// ticks 1 and 2 and counts from tick 3. No rv22 test covers this path:
/// with that release removed all 116 tests pass and P stays frozen.
#[test]
fn a_break_in_one_branch_ends_a_losing_branchs_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  spawn P
  loop {{
    race {{
      suspend others {{
        wait 50
      }}
    }} with {{
      wait 2
      break
    }}
  }}
  loop {{ yield }}
}}
start S
"
    );
    assert_eq!(var(&records(&src, 6, &[]), "n"), [0, 0, 0, 1, 2, 3]);
}

/// The same for `return` out of a handler's race.
#[test]
fn a_return_in_one_branch_ends_a_losing_branchs_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  on press a {{
    race {{
      suspend others {{
        wait 50
      }}
    }} with {{
      wait 2
      return
    }}
  }}
  spawn P
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 7, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 2, 3]);
}

/// F5: `for t in list` over an array of references visits every element;
/// 04 ▸ 3's skip of a slot killed this tick is a rule for `for s in pool`.
/// exec.rs ▸ run's `Frame::For` skips any reference element that is killed
/// or freed (a reference element reads `none` there, and the body must
/// see it), so the body runs once here, not twice.
#[test]
fn a_for_over_an_array_of_references_visits_a_killed_one() {
    let src = "var c: u8 = 0
pool fs: F[2]
actor F 8x8 {
  loop { yield }
}
scene S {
  list: F?[2]
  let a = spawn F in fs
  list[0] = a
  list[1] = spawn F in fs
  if a != none {
    kill a
  }
  for t in list {
    c += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[]);
    assert_eq!(var(&r, "c"), [2, 2, 2]);
}

/// F6: a new scene starts "with its pools empty" (04 ▸ 3 ▸ Lifecycle), so
/// a scene field default that reads `H.alive` reads false. lifecycle.rs ▸
/// start_scene runs the defaults before it empties the groups, so the old
/// scene's H is still in its slot and reads true (its fields likewise).
#[test]
fn a_new_scenes_default_does_not_see_the_old_scenes_actors() {
    let src = "var seen: u8 = 9
actor H 8x8 {
  loop { yield }
}
scene S {
  spawn H
  yield
  goto T
}
scene T {
  alive_then: bool = H.alive
  seen = alive_then as u8
  loop { yield }
}
start S
";
    let r = records(src, 4, &[]);
    assert_eq!(var(&r, "seen"), [9, 9, 0, 0]);
}

/// F7: a bounded loop of 90,000 iterations in one tick passes `ldh check`;
/// the ROM would run it in some 26 frames of lag (about 20 cycles an
/// iteration), which 04 allows (a lag frame shows the previous frame).
/// exec.rs ▸ STEPS_PER_TICK (262,144 steps) stops it with
/// `Limit::StepBudget` at about 3 steps an iteration.
#[test]
fn a_long_bounded_loop_in_one_tick_runs() {
    let src = "var x: u32 = 0
scene S {
  repeat 300 {
    repeat 300 {
      x += 1
    }
  }
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "x"), [90000]);
}

/// A chain of `n` procs, each calling the next as a statement (with an
/// argument), the last writing `x`.
fn proc_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!("proc p{i}(v: i8) {{\n  p{}(v)\n}}\n", i + 1));
    }
    src.push_str(&format!("proc p{n}(v: i8) {{\n  x = v\n}}\n"));
    src.push_str("var x: i8 = 0\nscene S {\n  p0(5)\n  loop { yield }\n}\nstart S\n");
    src
}

#[test]
fn the_proc_chain_checks_clean() {
    assert!(checks_clean(&proc_chain(300)));
}

/// 76 proc statements deep run.
#[test]
fn a_proc_statement_chain_of_76_runs() {
    let r = records(&proc_chain(76), 1, &[]);
    assert_eq!(var(&r, "x"), [5]);
}

/// F8: a proc called as a statement charges BODY_WEIGHT (25 units, 21,250
/// bytes) and not CALL_WEIGHT (stmts.rs ▸ Stmt::Call goes to `user_call`
/// with no `deeper`; call.rs ▸ run_body), but a level stacks about 26 KB
/// (`run`, `stmt`, `user_call`, `bind_args`, `run_body`): 82 levels
/// overflow, where the guard stops at 83. A chain of 300 must stop with
/// `Limit::Depth`.
#[test]
fn a_long_proc_statement_chain_stops_at_the_guard() {
    match outcome(&proc_chain(300), 1, &[]) {
        Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        other => panic!("expected the depth guard, got {:?}", other.map(|_| ())),
    }
}

/// The count F9 runs passed `ldh check`; since leaf `RZoSi3` it is
/// D-LITERAL-RANGE, so this pin of the gap now asserts the refusal.
#[test]
fn a_count_past_u32_in_every_is_refused() {
    assert!(!checks_clean(&every_past_u32(1)));
    assert!(!checks_clean(&every_past_u32(0)));
}

/// `every 2^32 + k`.
fn every_past_u32(k: u64) -> String {
    format!(
        "var n: u8 = 0\nscene S {{\n  every {} {{\n    n += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        (1u64 << 32) + k
    )
}

/// F9: `every 4294967297` (2^32 + 1) passes `ldh check`; model.rs ▸
/// trigger casts the count `as u32`, so it runs as `every 1` and fires
/// from tick 1 (a silent wrong value), and `every 4294967296` runs as
/// `every 0` and stops with `Limit::EveryZero`. Either must wait past the
/// run, or stop with a typed limit naming the count.
#[test]
fn a_count_past_u32_in_every_does_not_wrap() {
    match refused(&every_past_u32(1), 4, "D-LITERAL-RANGE") {
        Ok(r) => assert_eq!(var(&r, "n"), [0, 0, 0, 0]),
        Err(RunError::Limit { limit, .. }) => assert_ne!(limit, Limit::EveryZero),
        Err(e) => panic!("{e:?}"),
    }
}

/// F10: `wait 4294967296` (2^32) in a scene's script passes `ldh check`;
/// stmts.rs ▸ wait converts the count with `u32::try_from` and names any
/// failure `Limit::NegativeWait`, though the count is positive. It must
/// wait past the run (as a huge `u32` wait does, saturating) or stop with
/// a limit that names what is wrong.
#[test]
fn a_wait_past_u32_is_not_called_negative() {
    let src = "var k: u8 = 0
scene S {
  wait 4294967296
  k = 1
}
start S
";
    // Refused since leaf `RZoSi3` (D-LITERAL-RANGE); it checked clean.
    assert!(!checks_clean(src));
    match refused(src, 3, "D-LITERAL-RANGE") {
        Ok(r) => assert_eq!(var(&r, "k"), [0, 0, 0]),
        Err(RunError::Limit { limit, .. }) => assert_ne!(limit, Limit::NegativeWait),
        Err(e) => panic!("{e:?}"),
    }
}

/// F11: `b.alive` on a reference (question 280, built in ldh-check) reads
/// true for a live actor. eval.rs ▸ field handles `alive` only on a kind
/// name; on a reference it looks for a field named `alive` and stops with
/// Unsupported "an actor field" (and on a freed reference it would stop
/// with DeadActor before that, where `alive` must read false).
#[test]
fn alive_on_a_reference_reads_true_for_a_live_actor() {
    let src = "var c: u8 = 0
pool fs: F[2]
actor F 8x8 {
  loop { yield }
}
scene S {
  let b = spawn F in fs
  yield
  if b.alive {
    c = 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[]);
    assert_eq!(var(&r, "c"), [0, 1, 1]);
}

/// S5: a kind with a pool and a single slot, both with an actor in slot 0.
/// `actors.P[0].hp` names either; the poke takes the first group's (the
/// pool's), and the record lists both as kind P, slot 0.
#[test]
fn s5_a_poke_at_a_kind_with_a_pool_and_a_single_slot_takes_the_pool() {
    let src = format!(
        "{HEAD}pool ps: P[2]
actor P 8x8 {{
  hp: u8 = 0
  loop {{ yield }}
}}
scene S {{
  spawn P
  spawn P in ps
  loop {{ yield }}
}}
start S
"
    );
    let mut inp = input(2, &[]);
    inp.pokes.push(ldh_ir::PokeGroup {
        tick: 1,
        pokes: vec![ldh_ir::Poke {
            path: "actors.P[0].hp".to_owned(),
            raw: 7,
        }],
    });
    let r = run(&parse_clean("t.ldh", &src), &inp).expect("the run");
    let last = &r[1];
    let who: Vec<(String, u8, i64)> = last
        .actors
        .iter()
        .map(|a| (a.kind.clone(), a.slot, a.fields["hp"]))
        .collect();
    // Spawn order: the single P first, then the pool's.
    assert_eq!(who, [("P".into(), 0, 0), ("P".into(), 0, 7)]);
}

/// The emitter goes on after a handler it entered issued `suspend others`,
/// as 04 ▸ 5 rules (Twenty-second round 1: a trail is frozen at its turn,
/// never in the middle of one): `n = 1` runs in tick 1.
#[test]
fn an_emitter_finishes_its_turn_after_its_emit_suspends_others() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  on go {
    suspend others {
      wait 3
    }
  }
  loop { yield }
}
scene S {
  on press a {
    emit go
    n = 1
  }
  spawn Q
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 1, 1]);
}

/// F4: a `proc` holding a `suspend others` that does not wait passes `ldh
/// check`; called from a trail it must suspend (or the checker must refuse
/// it). The interpreter stops with Unsupported "`suspend` outside a trail"
/// at "" (exec.rs ▸ try_issue), since a callable's body runs with no label.
#[test]
fn a_suspend_in_a_proc_runs() {
    let src = "var n: u8 = 0
proc bump() {
  suspend others {
    n += 1
  }
}
scene S {
  bump()
  loop { yield }
}
start S
";
    let r = records(src, 2, &[]);
    assert_eq!(var(&r, "n"), [1, 1]);
}
