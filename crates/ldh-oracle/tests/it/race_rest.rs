//! Leaf V2ggwo, the rest of race completeness on the ROM (races65): a
//! race `finally` in a kind a `recycle` pool's spawn replaces (the
//! replacing spawn calls the replaced member's abort entries, ldh-interp
//! replaced.rs ▸ recycle), review rv168's suspected `when` edge after a
//! replacement, `suspend others` in a race branch, a named `suspend`, a
//! race with `finally` or a `par` in a task, and what a `finally` may
//! hold (a `return`, a `race`, a `suspend`). Built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// The replaced member's waiting trails' `finally` bodies run at the
/// spawn, its handlers' first and then its main script's (ldh-interp
/// lifecycle.rs ▸ abort_trails), with its own fields, before the
/// arguments; the spawner's `let`, held in a temporary across the spawn,
/// survives the abort entries' own temporaries.
const RECYCLED: &str = r#"game RecycledFinally { target: dmg, edition: 1 }
var last: u8 = 0
var prev: u8 = 0
var seen: u16 = 0
var n: u8 = 0
actor Shot 8x8 {
  id: u8 = 0
  on press b {
    race {
      wait 80
    } with {
      wait 90
    } finally {
      prev = last
      last = id * 10 + 2
    }
  }
  race {
    wait 99
  } with {
    wait press a
  } finally {
    n += 1
    prev = last
    last = id * 10 + 1
  }
  loop { yield }
}
pool shots: Shot[2] recycle
scene S {
  spawn Shot(id: 1) in shots
  spawn Shot(id: 2) in shots
  loop {
    wait 5
    let x = n * 3 + last
    spawn Shot(id: n + 3) in shots
    seen = seen + x as u16
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_replaced_members_finally_runs_at_the_spawn() {
    must_agree(
        "rest-recycled",
        RECYCLED,
        &keys(40, r#"[2, ["b"]], [3, []], [17, ["a"]], [18, []]"#),
    );
}

/// Review rv168 SUSPECTED (1), the reachable neighbor: a `when` handler
/// busy in a member that scene code's spawn replaces. The new member's
/// edge starts false, so its condition, still true, fires at its first
/// turn.
const WHEN_REPLACED: &str = r#"game WhenReplaced { target: dmg, edition: 1 }
var fires: u8 = 0
var c: bool = false
actor W 8x8 {
  id: u8 = 0
  when c {
    fires += 1
    wait 30
  }
  loop { yield }
}
pool ws: W[1] recycle
scene S {
  spawn W(id: 1) in ws
  wait 3
  c = true
  wait 3
  spawn W(id: 2) in ws
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_replaced_busy_when_handlers_successor_fires() {
    must_agree("rest-when-replaced", WHEN_REPLACED, &ticks(20));
}

/// Review rv168 SUSPECTED (1) as written: a busy `when` handler whose
/// spawn replaces its own slot. The ROM refuses the spawn (code its own
/// members run, recycles.rs ▸ may_replace_running), so the track block's
/// skip is never reached with a replaced slot.
const WHEN_SELF: &str = r#"game WhenSelf { target: dmg, edition: 1 }
var fires: u8 = 0
var t: u8 = 0
actor W 8x8 {
  when t > 3 {
    fires += 1
    yield
    spawn W() in ws
  }
  loop { yield }
}
pool ws: W[1] recycle
scene S {
  spawn W() in ws
  every frame { t += 1 }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_when_handler_replacing_its_own_slot_is_refused() {
    agrees_or_is_refused(
        "rest-when-self",
        WHEN_SELF,
        &ticks(12),
        "from code its own members can run",
    );
}

/// What a `finally` may hold that does not wait (04 ▸ 4; question 365):
/// a `return` leaves the `finally` only (the races entered in it left
/// first, their own `finally` bodies run); a `race` in it is its first
/// branch, which cannot wait, then its `finally`; a `par` is each branch
/// in order; a `suspend` issues and ends inside the body, so only the
/// body is seen. Each at the join, at an exit and in phase 5's abort.
const IN_FINALLY: &str = r#"game InFinally { target: dmg, edition: 1 }
var x: u8 = 0
var y: u8 = 0
var z: u8 = 0
var n: u8 = 0
var after: u8 = 0
var t: u8 = 0
actor C 8x8 {
  loop {
    t += 1
    yield
  }
}
pool cs: C[1]
actor K 8x8 {
  race {
    wait 99
  } with {
    wait 98
  } finally {
    par {
      z += 1
    } with {
      z += 10
      return
    } with {
      z += 100
    } finally {
      y += 1
    }
    z += 50
  }
}
pool ks: K[1]
scene S {
  spawn C in cs
  spawn K in ks
  race {
    yield
  } with {
    wait 9
  } finally {
    race {
      x += 1
      if x < 9 {
        return
      }
      x = 77
    } with {
      x = 2
    } finally {
      y += 1
    }
    x += 10
  }
  loop {
    race {
      yield
      break
    } with {
      wait 9
    } finally {
      suspend others {
        n += 1
      }
      if n > 0 {
        return
      }
      n = 99
    }
  }
  after = 1
  wait 2
  for k in ks {
    kill k
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_finally_holds_a_return_a_race_a_par_and_a_suspend() {
    must_agree("rest-in-finally", IN_FINALLY, &ticks(12));
}

/// `suspend others` in a race branch (04 ▸ 5, Revision 48): a branch's
/// suspension ends at the statement that leaves its body, and when its
/// branch loses, at the race's end; a later branch, on its own record,
/// freezes the trails after it in the walk from its turn. Each owner here
/// counts its own turns, so a frozen tick shows in its count.
const BRANCH_SUSPEND: &str = r#"game BranchSuspend { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var f: u8 = 0
var g: u8 = 0
var phase: u8 = 0
actor P 8x8 {
  loop {
    n += 1
    yield
  }
}
actor Q 8x8 {
  id: u8 = 0
  loop {
    race {
      wait 4
    } with {
      wait 2
      suspend others {
        wait 5
        m += 10
      }
    }
    m += id
    wait 3
  }
}
pool qs: Q[2]
scene S {
  spawn P
  race {
    suspend others {
      wait 50
    }
  } with {
    wait 3
  } finally {
    f += 1
  }
  phase = 1
  race {
    wait 6
  } with {
    wait 1
    suspend others {
      wait 30
    }
  }
  phase = 2
  loop {
    race {
      suspend others {
        wait 2
        break
      }
    } with {
      wait 9
    }
  }
  phase = 3
  race {
    wait 2
    g = 1
  } with {
    suspend others {
      wait 40
    }
  }
  phase = 4
  spawn Q(id: 1) in qs
  spawn Q(id: 2) in qs
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_branchs_suspension_ends_when_it_loses_or_leaves() {
    must_agree("rest-branch-suspend", BRANCH_SUSPEND, &ticks(60));
}

/// A `return` in one branch ends a losing branch's suspension; the trail
/// ends there.
const RETURN_SUSPEND: &str = r#"game ReturnSuspend { target: dmg, edition: 1 }
var n: u8 = 0
var after: u8 = 0
actor P 8x8 {
  loop {
    n += 1
    yield
  }
}
scene S {
  spawn P
  on press a {
    race {
      wait 3
      return
    } with {
      suspend others {
        wait 30
      }
    }
    after = 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_in_one_branch_ends_a_losing_branchs_suspension() {
    must_agree(
        "rest-return-suspend",
        RETURN_SUSPEND,
        &keys(14, r#"[2, ["a"]], [3, []]"#),
    );
}

/// A `return` out of a race inside an awaited task leaves the race (its
/// later branch's record nulled) and ends the task; from a later branch,
/// at its parent's turn.
const TASK_RETURN: &str = r#"game TaskReturn { target: dmg, edition: 1 }
var n: u8 = 0
var k: u8 = 0
var after: u8 = 0
task t() {
  race {
    wait 3
    return
  } with {
    loop {
      n += 1
      yield
    }
  }
  n = 99
}
task u() {
  race {
    wait 30
  } with {
    wait 2
    return
  }
  n = 98
}
scene S {
  await t()
  after = 1
  await u()
  after = 2
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_out_of_a_race_in_a_task_leaves_the_race() {
    must_agree("rest-task-return", TASK_RETURN, &ticks(14));
}

/// A race with `finally`, and a `par`, in an awaited task (04 ▸ 4): the
/// statement's byte is in the task's frame; its `finally` runs at its
/// join, and once when the race branch awaiting the task loses, with the
/// task's own locals (rv71's probe).
const TASK_FINALLY: &str = r#"game TaskFinally { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var p: u8 = 0
task t(k: u8) {
  let j = k + 1
  race {
    wait 9
  } with {
    wait 9
  } finally {
    n += 1
    got = j
  }
}
task v() {
  par {
    wait 2
    p += 1
  } with {
    wait 3
    p += 10
  } finally {
    p += 100
  }
}
scene S {
  race {
    await t(4)
  } with {
    wait 2
  }
  await v()
  await t(7)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_finally_and_a_par_in_a_task() {
    must_agree("rest-task-finally", TASK_FINALLY, &ticks(20));
}

/// A named `suspend` (04 ▸ 5; ldh-interp memory.rs ▸ freezes): the kinds
/// it names are frozen (their `every frame`, scripts and handlers), the
/// scene and other kinds run on; nested suspensions of one trail union,
/// each body's end ending only its own set; a race's losing branch's ends
/// at the race. Each actor counts its frames.
fn named(stmts: &str) -> String {
    format!(
        "game Named {{ target: dmg, edition: 1 }}\nvar a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\nvar s: u8 = 0\n\
         actor A 8x8 {{\n  every frame {{ a += 1 }}\n}}\n\
         actor B 8x8 {{\n  every frame {{ b += 1 }}\n}}\n\
         actor C 8x8 {{\n  every frame {{ c += 1 }}\n}}\n\
         scene S {{\n  every frame {{ s += 1 }}\n  spawn A\n  spawn B\n  spawn C\n  yield\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_named_suspends_freeze_the_union() {
    let src = named("  suspend A {\n    suspend B {\n      wait 2\n    }\n    wait 2\n  }");
    must_agree("rest-named-union", &src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_suspend_others_nested_in_a_named_one() {
    let src = named("  suspend A {\n    suspend others {\n      wait 2\n    }\n    wait 2\n  }");
    must_agree("rest-named-others", &src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_sibling_branches_named_suspends_end_each_their_own() {
    let src = named(
        "  par {\n    suspend A {\n      wait 2\n    }\n  } with {\n    suspend B {\n      wait 4\n    }\n  }",
    );
    must_agree("rest-named-par", &src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_aborted_branchs_named_suspend_ends_at_the_race() {
    let src = named(
        "  suspend A {\n    race {\n      wait 2\n    } with {\n      suspend B {\n        wait 9\n      }\n    }\n    wait 2\n  }",
    );
    must_agree("rest-named-race", &src, &ticks(10));
}

/// A second issuer the first's named set does not freeze waits to issue
/// until the first's suspension ends, then begins at its own turn (04 ▸
/// 5, the two-issuer rule).
const NAMED_WAITS: &str = r#"game NamedWaits { target: dmg, edition: 1 }
var now: u8 = 0
var s: u8 = 0
var e: u8 = 0
actor A 8x8 {
}
actor B 8x8 {
}
actor C 8x8 {
  wait 1
  suspend A {
    s = now
    wait 2
  }
  e = now
  loop { yield }
}
scene S {
  every frame { now += 1 }
  spawn A
  spawn B
  spawn C
  yield
  suspend B {
    wait 3
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_second_named_issuer_waits_for_the_first() {
    must_agree("rest-named-waits", NAMED_WAITS, &ticks(12));
}

/// A named pool whose kind has no member outside it freezes as its kind
/// does; a pool and a kind named together; an `emit` enters an unnamed
/// kind's handler and not a named one's, and phase 4 runs for the kinds
/// not named (review rv71 F3).
const NAMED_POOL: &str = r#"game NamedPool { target: dmg, edition: 1 }
var a: u8 = 0
var c: u8 = 0
var d: u8 = 0
var hits: u8 = 0
var pinged: u8 = 0
var phase: u8 = 0
actor Shot 8x8 {
  every frame { a += 1 }
  on ping { pinged += 1 }
}
actor C 8x8 {
  every frame { c += 1 }
  on ping { pinged += 10 }
}
actor D 8x8 {
  every frame { d += 1 }
  on hit E { hits += 1 }
}
actor E 8x8 {
}
event ping
pool shots: Shot[2]
scene S {
  spawn Shot in shots
  spawn Shot in shots
  spawn C
  spawn D(pos: (40, 40))
  spawn E(pos: (42, 42))
  yield
  suspend shots {
    emit ping
    wait 3
  }
  phase = 1
  wait 2
  suspend shots, C {
    emit ping
    wait 3
  }
  phase = 2
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_named_pool_and_kind_freeze_and_others_run() {
    must_agree("rest-named-pool", NAMED_POOL, &ticks(14));
}

/// A named pool whose kind has members in another pool is refused: the
/// ROM's freeze tests are by kind.
const NAMED_TWO_POOLS: &str = r#"game NamedTwoPools { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
actor Shot 8x8 {
  id: u8 = 0
  every frame {
    if id == 1 {
      a += 1
    } else {
      b += 1
    }
  }
}
pool shots: Shot[2]
pool sparks: Shot[2]
scene S {
  spawn Shot(id: 1) in shots
  spawn Shot(id: 2) in sparks
  yield
  suspend shots {
    wait 3
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_named_pool_sharing_its_kind_is_refused() {
    agrees_or_is_refused(
        "rest-named-two-pools",
        NAMED_TWO_POOLS,
        &ticks(8),
        "a named `suspend` of a pool whose kind",
    );
}

/// A single actor's main script names another kind: its own handler runs
/// on, the named kind's script stands still and its `wait` does not
/// count.
const NAMED_BY_ACTOR: &str = r#"game NamedByActor { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var h: u8 = 0
actor W 8x8 {
  loop {
    wait 2
    n += 1
  }
}
actor I 8x8 {
  every frame { h += 1 }
  wait 3
  suspend W {
    wait 5
    m = n
  }
  loop { yield }
}
pool ws: W[2]
scene S {
  spawn W in ws
  spawn W in ws
  spawn I
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actors_named_suspend_freezes_a_pooled_kind() {
    must_agree("rest-named-actor", NAMED_BY_ACTOR, &ticks(16));
}
