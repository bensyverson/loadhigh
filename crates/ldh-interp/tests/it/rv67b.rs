//! Review rv67b's interpreter probes of 017f1d7d (a `finally` runs as its
//! trail's proc body however its race ends; unary minus on fx/px checked),
//! f04595f3 (spawn into a pool parameter) and 1fc034b9 (`pool.first`).
//! Red probes are ignored with their finding; the rest pin what was
//! checked and found sound.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn last(src: &str, ticks: u32, names: &[&str]) -> Vec<i64> {
    let r = outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    let x = r.last().expect("a record");
    names.iter().map(|n| x.vars[*n]).collect()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

fn overflows(r: &Result<Vec<TraceRecord>, RunError>) -> bool {
    matches!(
        r,
        Err(RunError::Debug {
            check: ldh_interp::DebugCheck::Overflow { .. },
            ..
        })
    )
}

// ---- finally order and scope ----

/// Three races nested in winning branches, each ended normally: their
/// `finally` bodies run innermost first (04 ▸ 4).
#[test]
fn rv67b_nested_normal_end_finallys_run_innermost_first() {
    let src = scene(
        "var s: u16 = 0\nvar after: u8 = 0\n",
        "  race {\n    race {\n      race {\n        yield\n      } with {\n        wait 9\n      } finally {\n        s = s * 10 + 1\n      }\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + 2\n    }\n  } with {\n    wait 9\n  } finally {\n    s = s * 10 + 3\n  }\n  after = 1",
    );
    assert_eq!(last(&src, 3, &["s", "after"]), [123, 1]);
}

/// A losing branch holding two nested races: their `finally` bodies run
/// innermost first, then the race's own; each once.
#[test]
fn rv67b_a_losers_nested_finallys_run_innermost_first_then_the_races() {
    let src = scene(
        "var s: u16 = 0\n",
        "  race {\n    yield\n  } with {\n    race {\n      race {\n        wait 9\n      } with {\n        wait 9\n      } finally {\n        s = s * 10 + 1\n      }\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + 2\n    }\n  } finally {\n    s = s * 10 + 3\n  }",
    );
    assert_eq!(last(&src, 4, &["s"]), [123]);
}

/// A winner and a loser due the same tick: the first in textual order
/// wins, the second is aborted unrun, its inner `finally` running.
#[test]
fn rv67b_winner_and_loser_due_the_same_tick() {
    let src = scene(
        "var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\nvar d: u8 = 0\n",
        "  race {\n    wait 1\n    a = 1\n  } with {\n    race {\n      wait 1\n      b = 1\n    } with {\n      wait 9\n    } finally {\n      c += 1\n    }\n  } finally {\n    d += 1\n  }",
    );
    assert_eq!(last(&src, 4, &["a", "b", "c", "d"]), [1, 0, 1, 1]);
}

/// A `return` in a `finally` inside a loop leaves only the `finally`
/// (rulings ▸ Seventy-eighth round 4): the loop goes round.
#[test]
fn rv67b_a_return_in_a_finally_in_a_loop_leaves_only_the_finally() {
    let src = scene(
        "var n: u8 = 0\nvar m: u8 = 0\nvar after: u8 = 0\n",
        "  loop {\n    race {\n      yield\n    } with {\n      wait 9\n    } finally {\n      n += 1\n      if n < 9 {\n        return\n      }\n      m = 1\n    }\n    if n == 3 {\n      break\n    }\n  }\n  after = 1",
    );
    assert_eq!(last(&src, 6, &["n", "m", "after"]), [3, 0, 1]);
}

/// A `break` in a race branch inside a loop: the race's `finally` runs
/// once and the loop is left; a `continue` goes round, the `finally`
/// running each time.
#[test]
fn rv67b_break_and_continue_out_of_a_race_in_a_loop() {
    let src = scene(
        "var f: u8 = 0\nvar g: u8 = 0\nvar after: u8 = 0\n",
        "  loop {\n    race {\n      yield\n      break\n    } with {\n      wait 9\n    } finally {\n      f += 1\n    }\n    g += 1\n  }\n  after = 1",
    );
    assert_eq!(last(&src, 4, &["f", "g", "after"]), [1, 0, 1]);
    let src = scene(
        "var i: u8 = 0\nvar f: u8 = 0\nvar g: u8 = 0\n",
        "  while i < 3 max 4 {\n    i += 1\n    race {\n      yield\n      continue\n    } with {\n      wait 9\n    } finally {\n      f += 1\n    }\n    g += 1\n  }",
    );
    assert_eq!(last(&src, 6, &["i", "f", "g"]), [3, 3, 0]);
}

/// A `return` in a winning branch inside a proc-less script: the inner
/// races' `finally` bodies and the outer's run, innermost first, then the
/// script ends (nothing after the race).
#[test]
fn rv67b_a_return_in_a_branch_runs_every_finally_once() {
    let src = scene(
        "var s: u16 = 0\nvar after: u8 = 0\n",
        "  race {\n    race {\n      yield\n      return\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + 1\n    }\n  } with {\n    race {\n      wait 9\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + 2\n    }\n  } finally {\n    s = s * 10 + 3\n  }\n  after = 1",
    );
    assert_eq!(last(&src, 4, &["s", "after"]), [123, 0]);
}

/// A `suspend others` in a race's `finally` at its normal end issues as
/// the trail and its body runs; the suspension ends with the body, so the
/// other trail runs again next tick.
#[test]
fn rv67b_a_suspend_in_a_finally_issues_and_ends() {
    let src = "var n: u8 = 0\nvar t: u8 = 0\n\
               actor C 8x8 {\n  loop {\n    t += 1\n    yield\n  }\n}\npool cs: C[1]\n\
               scene S {\n  spawn C in cs\n  race {\n    yield\n  } with {\n    wait 9\n  } finally {\n    suspend others {\n      n += 1\n    }\n  }\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 4).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r[3].vars["n"], 1);
    assert_eq!(r[3].vars["t"], 3);
}

/// A race nested 150 deep in winning branches, each with a `finally`, all
/// ending normally the same tick: the checker accepts it, and before
/// 017f1d7d the `finally` bodies were frames on the trail. Now each runs
/// inside its race's turn, so its depth is charged. (200 deep stops with
/// `Limit::Depth` at the races' start, before any `finally`: the known
/// 189-level race bound, depth.rs ▸ RACE_WEIGHT.)
#[test]
fn rv67b_deep_normal_end_finallys_run() {
    let mut body = String::from("yield");
    for _ in 0..150 {
        body = format!("race {{\n{body}\n}} with {{\nwait 9\n}} finally {{\nx += 1\n}}");
    }
    let src = format!("var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nstart S\n");
    assert_eq!(last(&src, 3, &["x"]), [150]);
}

// ---- spawn into a pool parameter ----

const ROCKS: &str = "actor Rock 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\npool rocks: Rock[2]\npool stones: Rock[3]\nvar fails: u8 = 0\n";

/// A pool parameter passed on through a second proc spawns into the pool
/// the first caller passed.
#[test]
fn rv67b_a_pool_parameter_passed_through_two_procs() {
    let src = scene(
        &format!(
            "{ROCKS}proc outer(p: pool Rock, i: u8) {{\n  inner(p, i)\n}}\nproc inner(q: pool Rock, i: u8) {{\n  spawn Rock(id: i) in q else {{\n    fails += 1\n  }}\n}}\nvar nr: u8 = 0\nvar ns: u8 = 0\n"
        ),
        "  outer(stones, 1)\n  outer(stones, 2)\n  outer(rocks, 3)\n  yield\n  nr = rocks.count\n  ns = stones.count",
    );
    assert_eq!(last(&src, 2, &["nr", "ns", "fails"]), [1, 2, 0]);
}

/// A kind's pool parameter passed on to a protocol's: the spawn there
/// lands in the pool first passed.
#[test]
fn rv67b_a_kind_pool_passed_on_as_a_protocol_pool() {
    let src = scene(
        "protocol Tagged { id: u8 }\nactor Rock: Tagged 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\npool rocks: Rock[2]\npool stones: Rock[2]\n\
         proc outer(p: pool Rock) {\n  inner(p)\n}\nproc inner(q: pool Tagged) {\n  spawn Tagged(id: 5) in q\n}\nvar nr: u8 = 0\nvar ns: u8 = 0\nvar f: u8 = 0\n",
        "  outer(stones)\n  yield\n  nr = rocks.count\n  ns = stones.count\n  if let s = stones.first {\n    f = s.id\n  }",
    );
    assert_eq!(last(&src, 2, &["nr", "ns", "f"]), [0, 1, 5]);
}

/// One protocol parameter given pools of two kinds; a full pool fails the
/// spawn into the `else`, and the other pool still takes one.
#[test]
fn rv67b_a_protocol_parameter_given_two_kinds_and_a_full_pool() {
    let src = scene(
        "protocol Tagged { id: u8 }\nactor Rock: Tagged 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\nactor Leaf: Tagged 8x8 {\n  w: u8 = 7\n  id: u8 = 0\n  loop { yield }\n}\npool rocks: Rock[1]\npool leaves: Leaf[2]\nvar fails: u8 = 0\n\
         proc put(q: pool Tagged, i: u8) {\n  spawn Tagged(id: i) in q else {\n    fails += 1\n  }\n}\nvar nr: u8 = 0\nvar nl: u8 = 0\n",
        "  put(rocks, 1)\n  put(rocks, 2)\n  put(leaves, 3)\n  yield\n  nr = rocks.count\n  nl = leaves.count",
    );
    assert_eq!(last(&src, 2, &["nr", "nl", "fails"]), [1, 1, 1]);
}

/// `spawn Actor(…) in into` with `into: pool Actor` (03 ▸ Pool parameters:
/// `pool Actor` takes any pool) sets the root fields only.
#[test]
fn rv67b_spawn_actor_into_a_pool_actor_parameter() {
    let src = scene(
        &format!(
            "{ROCKS}proc put(q: pool Actor) {{\n  spawn Actor(pos: (3, 4)) in q else {{\n    fails += 1\n  }}\n}}\nvar ns: u8 = 0\n"
        ),
        "  put(stones)\n  yield\n  ns = stones.count",
    );
    assert_eq!(last(&src, 2, &["ns", "fails"]), [1, 0]);
}

// ---- pool.first ----

/// `first` after a `kill` of the lowest member in the same tick reads the
/// next live member; a member spawned this tick into the slot freed is not
/// live (the slot is not reused until next tick anyway).
#[test]
fn rv67b_first_after_a_kill_in_the_same_tick() {
    let src = scene(
        &format!("{ROCKS}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 9\n"),
        "  spawn Rock(id: 1) in stones\n  spawn Rock(id: 2) in stones\n  yield\n  if let r = stones.first {\n    kill r\n  }\n  spawn Rock(id: 3) in stones\n  if let r = stones.first {\n    a = r.id\n    kill r\n  }\n  c = 0\n  if let r = stones.first {\n    c = r.id\n  }\n  yield\n  if let r = stones.first {\n    b = r.id\n  }",
    );
    assert_eq!(last(&src, 3, &["a", "c", "b"]), [2, 0, 3]);
}

/// `first` of an empty pool through a `pool Actor` parameter is none, and
/// of a pool whose slot 0 is free and slot 1 live, the slot 1 member.
#[test]
fn rv67b_first_through_a_pool_actor_parameter() {
    let src = scene(
        &format!(
            "{ROCKS}fn has(q: pool Actor) -> bool {{\n  return q.first != none\n}}\nvar e: bool = true\nvar h: bool = false\nvar x: u8 = 0\n"
        ),
        "  e = has(rocks)\n  let r0 = spawn Rock(id: 1) in rocks\n  spawn Rock(id: 2) in rocks\n  yield\n  if let r = r0 {\n    kill r\n  }\n  yield\n  h = has(rocks)\n  if let r = rocks.first {\n    x = r.id\n  }",
    );
    assert_eq!(last(&src, 3, &["e", "h", "x"]), [0, 1, 2]);
}

// ---- unary minus on fx and px ----

/// Negation at fixed point's boundaries: only the signed minimum stops.
#[test]
fn rv67b_fixed_point_negation_at_the_boundaries() {
    for (ty, v, over) in [
        ("fx", "-128.0", true),
        ("fx", "-127.99609375", false),
        ("fx", "127.99609375", false),
        ("fx", "0.0", false),
        ("fx", "-0.00390625", false),
        ("px", "-32768.0", true),
        ("px", "-32767.99609375", false),
        ("px", "32767.99609375", false),
    ] {
        let src = scene(
            &format!("var a: {ty} = {v}\nvar r: {ty} = 0.0\n"),
            "  r = -a",
        );
        let out = outcome(&src, 1);
        assert_eq!(overflows(&out), over, "-({v}: {ty}): {out:?}");
    }
}

/// `abs` agrees with unary minus at fixed point's minimum: both stop, and
/// one past it both fit.
#[test]
fn rv67b_abs_agrees_with_negation_at_fixed_points_minimum() {
    for (ty, v, over) in [
        ("fx", "-128.0", true),
        ("fx", "-127.99609375", false),
        ("px", "-32768.0", true),
        ("px", "-32767.99609375", false),
    ] {
        let neg = outcome(
            &scene(
                &format!("var a: {ty} = {v}\nvar r: {ty} = 0.0\n"),
                "  r = -a",
            ),
            1,
        );
        let abs = outcome(
            &scene(
                &format!("var a: {ty} = {v}\nvar r: {ty} = 0.0\n"),
                "  r = abs(a)",
            ),
            1,
        );
        let abs_stops = matches!(abs, Err(RunError::Debug { .. }));
        assert_eq!(
            (overflows(&neg), abs_stops),
            (over, over),
            "{ty} {v}: {abs:?}"
        );
    }
}

/// A negated vector of fixed point components stops at a component's
/// minimum, as its scalar does.
#[test]
fn rv67b_a_vector_negation_stops_at_a_components_minimum() {
    let src = scene(
        "var a: vel2 = (-128.0, 1.0)\nvar r: vel2 = (0, 0)\n",
        "  r = -a",
    );
    assert!(overflows(&outcome(&src, 1)));
    let src = scene(
        "var a: vel2 = (-127.5, 1.0)\nvar r: vel2 = (0, 0)\n",
        "  r = -a",
    );
    assert!(outcome(&src, 1).is_ok());
}

/// A negative fixed point literal at the minimum is a literal, not a
/// negation of 128.0, so it does not stop.
#[test]
fn rv67b_the_minimum_as_a_literal_does_not_stop() {
    let src = scene(
        "var r: fx = 0.0\nvar q: px = 0.0\n",
        "  r = -128.0\n  q = -32768.0",
    );
    assert!(outcome(&src, 1).is_ok(), "{:?}", outcome(&src, 1));
}

/// A race with no wait inside a `finally` checks clean; a `return` in its
/// branch runs the inner race's `finally` and leaves only the outer
/// `finally` (rulings ▸ Seventy-eighth round 4), so `x += 10` is skipped
/// and the script goes on.
#[test]
fn rv67b_a_return_in_a_race_inside_a_finally() {
    for aborted in [false, true] {
        let race = if aborted {
            "  race {\n    race {\n      wait 9\n    } with {\n      wait 9\n    } finally {\nFIN\n    }\n  } with {\n    yield\n  }\n"
        } else {
            "  race {\n    yield\n  } with {\n    wait 9\n  } finally {\nFIN\n  }\n"
        };
        let fin = "    race {\n      x = 1\n      return\n    } with {\n      x = 2\n    } finally {\n      y += 1\n    }\n    x += 10";
        let src = scene(
            "var x: u8 = 0\nvar y: u8 = 0\nvar after: u8 = 0\n",
            &format!("{}  after = 1", race.replace("FIN", fin)),
        );
        assert_eq!(
            last(&src, 3, &["x", "y", "after"]),
            [1, 1, 1],
            "aborted {aborted}"
        );
    }
}

/// Races nested 150 deep through `finally` bodies, each race ending
/// normally at once (no wait in a `finally`): the recursion now runs
/// through race_turn ▸ run_finally at the normal end, and is charged.
#[test]
fn rv67b_races_nested_in_finallys_ending_normally() {
    let mut body = String::from("x += 1");
    for _ in 0..150 {
        body = format!("race {{\nx += 1\n}} with {{\nx += 0\n}} finally {{\n{body}\n}}");
    }
    let src = format!(
        "var x: u8 = 0\nscene S {{\nrace {{\nyield\n}} with {{\nwait 9\n}} finally {{\n{body}\n}}\nloop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(last(&src, 3, &["x"]), [151]);
}

// ---- protocols, now run ----

const SCORED: &str = "protocol Scored { let score: u8, hp: u8 }\n\
actor A: Scored 8x8 {\n  hp: u8 = 1\n  score: u8 = 3\n  loop { yield }\n}\n\
actor B: Scored 8x8 {\n  w: u8 = 9\n  score: u8 = 5\n  hp: u8 = 2\n  loop { yield }\n}\n\
pool as_: A[2]\npool bs: B[2]\n";

/// A protocol's `let` field and its plain field read through a protocol
/// pool parameter, each kind declaring them in its own order.
#[test]
fn rv67b_a_protocols_fields_read_through_a_pool_parameter() {
    let src = scene(
        &format!(
            "{SCORED}fn total(p: pool Scored) -> u8 {{\n  var t: u8 = 0\n  for x in p {{\n    t += x.score * 10 + x.hp\n  }}\n  return t\n}}\nvar ta: u8 = 0\nvar tb: u8 = 0\n"
        ),
        "  spawn A in as_\n  spawn B in bs\n  spawn B in bs\n  yield\n  ta = total(as_)\n  tb = total(bs)",
    );
    assert_eq!(last(&src, 2, &["ta", "tb"]), [31, 104]);
}

/// A protocol spawn sets the protocol's field where each kind declares it,
/// leaving the kind's own fields at their defaults.
#[test]
fn rv67b_a_protocol_spawn_sets_fields_by_name() {
    let src = scene(
        &format!(
            "{SCORED}proc put(p: pool Scored, h: u8) {{\n  spawn Scored(hp: h) in p\n}}\nfn total(p: pool Scored) -> u8 {{\n  var t: u8 = 0\n  for x in p {{\n    t += x.score * 10 + x.hp\n  }}\n  return t\n}}\nvar ta: u8 = 0\nvar tb: u8 = 0\nvar w: u8 = 0\n"
        ),
        "  put(as_, 7)\n  put(bs, 8)\n  yield\n  ta = total(as_)\n  tb = total(bs)\n  if let b = bs.first {\n    w = b.w\n  }",
    );
    assert_eq!(last(&src, 2, &["ta", "tb", "w"]), [37, 58, 9]);
}

/// A spawn into a pool parameter whose result is kept: a `K?` that reads
/// none when the pool passed is full, and the member spawned otherwise.
#[test]
fn rv67b_a_spawn_into_a_pool_parameter_returns_the_member_or_none() {
    let src = scene(
        "actor Rock 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\npool rocks: Rock[1]\n\
         proc put(q: pool Rock, i: u8) -> u8 {\n  if let r = spawn Rock(id: i) in q {\n    return r.id\n  }\n  return 99\n}\nvar a: u8 = 0\nvar b: u8 = 0\n",
        "  a = put(rocks, 4)\n  b = put(rocks, 5)",
    );
    assert_eq!(last(&src, 1, &["a", "b"]), [4, 99]);
}

/// Two losers, each with its own local, each aborted with a `finally` that
/// reads it: each sees its own, and the race's own `finally` sees the
/// script's local, not a branch's.
#[test]
fn rv67b_losers_finallys_see_their_own_locals() {
    let src = scene(
        "var s: u16 = 0\n",
        "  let z: u16 = 7\n  race {\n    let w: u16 = 1\n    yield\n    s = s * 10 + w\n  } with {\n    let a: u16 = 3\n    race {\n      let a2: u16 = a + 1\n      wait 9\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + a\n    }\n  } with {\n    let b: u16 = 5\n    race {\n      wait 9\n    } with {\n      wait 9\n    } finally {\n      s = s * 10 + b\n    }\n  } finally {\n    s = s * 10 + z\n  }",
    );
    assert_eq!(last(&src, 3, &["s"]), [1357]);
}

/// A `finally` may not spawn or kill, through a callable at any depth (04
/// ▸ 3 ▸ Lifecycle, D-FINALLY-EFFECT): a proc that spawns into, or kills
/// through, a pool parameter is refused there too, so the interpreter
/// never runs it.
#[test]
fn rv67b_a_finally_may_not_spawn_or_kill_through_a_pool_parameter() {
    for (procs, call) in [
        (
            "proc put(q: pool Rock) {\n  spawn Rock(id: 1) in q\n}\n",
            "put(stones)",
        ),
        (
            "proc cull(q: pool Rock) {\n  for b in q {\n    kill b\n  }\n}\n",
            "cull(stones)",
        ),
        (
            "proc put(q: pool Rock) {\n  spawn Rock(id: 1) in q\n}\nproc via(p: pool Rock) {\n  put(p)\n}\n",
            "via(stones)",
        ),
    ] {
        let src = format!(
            "{HEAD}{}",
            scene(
                &format!("{ROCKS}{procs}"),
                &format!(
                    "  race {{\n    yield\n  }} with {{\n    wait 9\n  }} finally {{\n    {call}\n  }}"
                ),
            )
        );
        let files = parse_clean("t.ldh", &src);
        crate::support::not_run(&files, "D-FINALLY-EFFECT");
    }
}

/// A pool parameter named as a declared pool is nearer than it: the spawn,
/// `count`, `first` and `for` in the callee read the pool passed.
#[test]
fn rv67b_a_pool_parameter_named_as_a_declared_pool() {
    let src = scene(
        &format!(
            "{ROCKS}proc put(rocks: pool Rock, i: u8) -> u8 {{\n  spawn Rock(id: i) in rocks\n  var t: u8 = 0\n  for r in rocks {{\n    t += r.id\n  }}\n  if let r = rocks.first {{\n    t += r.id * 10\n  }}\n  return t + rocks.count * 100\n}}\nvar a: u8 = 0\nvar nr: u8 = 0\nvar ns: u8 = 0\n"
        ),
        "  spawn Rock(id: 2) in stones\n  yield\n  a = put(stones, 5)\n  yield\n  nr = rocks.count\n  ns = stones.count",
    );
    // In the call: stones holds id 2 live (5 is reserved, not live): 2 +
    // 20 + 100.
    assert_eq!(last(&src, 3, &["a", "nr", "ns"]), [122, 0, 2]);
}

/// A pool argument in parentheses or an `if` (which 03 Revision 141 lets
/// the checkers attribute): the callee spawns into, counts and reads
/// `first` of the pool chosen.
#[test]
fn rv67b_a_pool_argument_chosen_by_an_if() {
    let src = scene(
        &format!(
            "{ROCKS}var go: bool = false\nproc put(q: pool Rock, i: u8) {{\n  spawn Rock(id: i) in q\n}}\nfn tally(q: pool Rock) -> u8 {{\n  return q.count\n}}\nfn low(q: pool Rock) -> u8 {{\n  if let r = q.first {{\n    return r.id\n  }}\n  return 0\n}}\nvar nr: u8 = 0\nvar ns: u8 = 0\nvar f: u8 = 0\n"
        ),
        "  put(if go { rocks } else { stones }, 6)\n  put((rocks), 7)\n  yield\n  nr = tally(if go { stones } else { rocks })\n  ns = tally((stones))\n  f = low(if go { rocks } else { stones })",
    );
    assert_eq!(last(&src, 2, &["nr", "ns", "f"]), [1, 1, 6]);
}
