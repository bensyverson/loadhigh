//! A full recycling pool's spawn that replaces a member whose trail is
//! running (question 430 (a); rulings ▸ Eighty-eighth round 3): the
//! member dies at the statement, its trail stops there as at its own
//! `kill self`, its `finally` bodies run with its old fields, and the new
//! member takes the slot. The member is the spawner, or a member up the
//! stack whose `emit` entered the handler that spawns (review rv71 F1).

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Each `Shot`'s (slot, generation, hp), by slot.
fn shots(r: &TraceRecord) -> Vec<(u8, u8, i64)> {
    let mut v: Vec<_> = r
        .actors
        .iter()
        .filter(|a| a.kind == "Shot")
        .map(|a| (a.slot, a.generation, a.fields["hp"]))
        .collect();
    v.sort();
    v
}

/// The `var`s named, from the last record.
fn vars(r: &[TraceRecord], names: &[&str]) -> Vec<i64> {
    let x = r.last().expect("a record");
    names.iter().map(|n| x.vars[*n]).collect()
}

/// A `Shot` whose trail, on its second tick and only with `hp` 1, runs
/// `body` inside a race whose `finally` keeps the `hp` it sees in `fin`;
/// `after` says whether the trail went past `body`.
fn shot(body: &str) -> String {
    format!(
        "var fin: u8 = 0\nvar after: u8 = 0\n\
         actor Shot 8x8 {{\n  hp: u8 = 0\n  if hp == 1 {{\n    race {{\n      {body}\n      after = 1\n      wait 99\n    }} with {{\n      wait 99\n    }} finally {{\n      fin = hp\n    }}\n  }}\n  loop {{ yield }}\n}}\n\
         pool shots: Shot[1] recycle\n"
    )
}

const SCENE: &str = "scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";

/// The spawner is the pool's oldest member: it dies at its own spawn, its
/// `finally` reads its own `hp`, it runs nothing past the spawn, and the
/// new member holds the slot at a new generation.
#[test]
fn the_spawner_dies_at_its_spawn() {
    let src = format!("{}{SCENE}", shot("spawn Shot(hp: 9) in shots"));
    let r = records(&src, 3);
    assert_eq!(vars(&r, &["fin", "after"]), [1, 0]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
    assert_eq!(shots(&r[2]), [(0, 1, 9)]);
}

/// The spawner's arguments read the spawner's fields, not the new
/// member's, though both are the same slot's: `hp + 8` is the old 1's.
#[test]
fn the_spawners_arguments_read_its_old_fields() {
    let src = format!("{}{SCENE}", shot("spawn Shot(hp: hp + 8) in shots"));
    let r = records(&src, 2);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
    assert_eq!(vars(&r, &["fin"]), [1]);
}

/// The new member's defaults read its own fields: `b` is its own `a` plus
/// one, never the spawner's `a`, which the spawner set to 50.
#[test]
fn the_new_members_defaults_read_its_own_fields() {
    let src = "var fin: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  a: u8 = 5\n  b: u8 = a + 1\n  if hp == 1 {\n    a = 50\n    race {\n      spawn Shot(hp: 9) in shots\n      wait 99\n    } with {\n      wait 99\n    } finally {\n      fin = a\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 2);
    let x = r.last().expect("a record");
    let s = x.actors.iter().find(|a| a.kind == "Shot").expect("a shot");
    assert_eq!((s.fields["a"], s.fields["b"], s.fields["hp"]), (5, 6, 9));
    assert_eq!(x.vars["fin"], 50, "the old member's finally read its own a");
}

/// The oldest member is up the stack: its `emit` enters the scene's
/// handler, which spawns into the full pool. The emitter's trail stops at
/// its `emit`, its `finally` reads its old `hp`, and the handler goes on
/// with the new member: its write through the spawn's reference lands on
/// the new member, and the pool shows no member for the rest of the tick.
#[test]
fn the_emitter_up_the_stack_dies_at_its_emit() {
    let src = format!(
        "{}var n: u8 = 9\nvar firsts: u8 = 0\n\
         scene S {{\n  on ping {{\n    let s = spawn Shot(hp: 9) in shots\n    s.hp = 7\n    n = shots.count\n    if shots.first == none {{\n      firsts = 1\n    }}\n  }}\n  spawn Shot(hp: 1) in shots\n  loop {{ yield }}\n}}\nstart S\n",
        shot("emit ping")
    );
    let r = records(&src, 3);
    assert_eq!(vars(&r, &["fin", "after", "n", "firsts"]), [1, 0, 0, 1]);
    assert_eq!(shots(&r[1]), [(0, 1, 7)]);
}

/// A proc the trail calls spawns: the trail stops there, the proc's later
/// statements included.
#[test]
fn a_proc_the_trail_calls_spawns() {
    let src = format!(
        "var later: u8 = 0\nproc fire() {{\n  spawn Shot(hp: 9) in shots\n  later = 1\n}}\n{}{SCENE}",
        shot("fire()")
    );
    let r = records(&src, 2);
    assert_eq!(vars(&r, &["fin", "after", "later"]), [1, 0, 0]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// A proc the trail calls emits, and the handler spawns: the proc stops
/// after its `emit`, and the trail with it.
#[test]
fn a_proc_the_trail_calls_emits() {
    let src = format!(
        "var later: u8 = 0\nproc ring() {{\n  emit ping\n  later = 1\n}}\n{}\
         scene S {{\n  on ping {{\n    spawn Shot(hp: 9) in shots\n  }}\n  spawn Shot(hp: 1) in shots\n  loop {{ yield }}\n}}\nstart S\n",
        shot("ring()")
    );
    let r = records(&src, 2);
    assert_eq!(vars(&r, &["fin", "after", "later"]), [1, 0, 0]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// The spawn is in one arm of a race: the other arm, aborted, runs its own
/// inner `finally` with the old fields too.
#[test]
fn a_race_arm_spawns() {
    let src = "var fin: u8 = 0\nvar fin2: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  if hp == 1 {\n    race {\n      race {\n        wait 99\n      } with {\n        wait 99\n      } finally {\n        fin2 = hp\n      }\n    } with {\n      spawn Shot(hp: 9) in shots\n      wait 99\n    } finally {\n      fin = hp\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 2);
    assert_eq!(vars(&r, &["fin", "fin2"]), [1, 1]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// The spawn is in a task the trail awaits: the task's body stops there.
#[test]
fn an_awaited_task_spawns() {
    let src = format!(
        "var later: u8 = 0\ntask fire() {{\n  spawn Shot(hp: 9) in shots\n  later = 1\n  yield\n}}\n{}{SCENE}",
        shot("await fire()")
    );
    let r = records(&src, 2);
    assert_eq!(vars(&r, &["fin", "after", "later"]), [1, 0, 0]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// Two of the old member's trails are running: its main script emits
/// `go`, its `on go` handler emits `ping`, and the scene's `on ping`
/// replaces it. Each trail stops and runs its `finally` with the old
/// fields, the handler's first.
#[test]
fn two_running_trails_of_the_replaced_member() {
    let src = "var fin: u8 = 0\nvar finh: u8 = 0\nvar order: u8 = 0\nvar after: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  on go {\n    race {\n      emit ping\n      after = 2\n      wait 99\n    } with {\n      wait 99\n    } finally {\n      finh = hp\n      order = order * 10 + 1\n    }\n  }\n  if hp == 1 {\n    race {\n      emit go\n      after = 1\n      wait 99\n    } with {\n      wait 99\n    } finally {\n      fin = hp\n      order = order * 10 + 2\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  on ping {\n    spawn Shot(hp: 9) in shots\n  }\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 2);
    assert_eq!(vars(&r, &["fin", "finh", "order", "after"]), [1, 1, 12, 0]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// The handler spawns twice: the second spawn replaces the first's new
/// member, reserved, before the old trail regains control; the old trail
/// still runs its `finally` with its own fields.
#[test]
fn a_second_recycle_of_the_slot_before_the_old_trail_regains_control() {
    let src = format!(
        "{}scene S {{\n  on ping {{\n    spawn Shot(hp: 9) in shots\n    spawn Shot(hp: 7) in shots\n  }}\n  spawn Shot(hp: 1) in shots\n  loop {{ yield }}\n}}\nstart S\n",
        shot("emit ping")
    );
    let r = records(&src, 2);
    assert_eq!(vars(&r, &["fin", "after"]), [1, 0]);
    assert_eq!(shots(&r[1]), [(0, 2, 7)]);
}

/// The new member's default calls a proc that spawns into the same full
/// pool, replacing its other member, which is waiting: that member's
/// `finally` runs at once, and the old trail's when it regains control.
#[test]
fn the_new_members_default_spawns_into_the_pool() {
    let src = "var fin: u8 = 0\nvar finb: u8 = 0\nvar after: u8 = 0\nvar go: u8 = 0\n\
               proc more() -> u8 {\n  if go == 1 {\n    go = 0\n    spawn Shot(hp: 5) in shots\n  }\n  return 3\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = more()\n  if hp == 1 {\n    yield\n    race {\n      go = 1\n      spawn Shot(hp: 9) in shots\n      after = 1\n      wait 99\n    } with {\n      wait 99\n    } finally {\n      fin = hp\n    }\n  }\n  if hp == 2 {\n    race {\n      wait 99\n    } with {\n      wait 99\n    } finally {\n      finb = hp\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[2] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  spawn Shot(hp: 2) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 3);
    assert_eq!(vars(&r, &["fin", "finb", "after"]), [1, 2, 0]);
    let mut got: Vec<(u8, i64, i64)> = r[2]
        .actors
        .iter()
        .filter(|a| a.kind == "Shot")
        .map(|a| (a.slot, a.fields["hp"], a.fields["k"]))
        .collect();
    got.sort();
    assert_eq!(got, [(0, 9, 3), (1, 5, 3)]);
}

/// An `on hit` handler of the oldest member emits, and the handler
/// replaces it: phase 4 enters nothing more for the pair, and the old
/// handler's `finally` reads its old fields.
#[test]
fn an_on_hit_handler_up_the_stack() {
    let src = "var fin: u8 = 0\nvar hits: u8 = 0\n\
               actor G 8x8 {\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  on hit G {\n    hits += 1\n    if hp == 1 {\n      race {\n        emit ping\n        wait 99\n      } with {\n        wait 99\n      } finally {\n        fin = hp\n      }\n    }\n  }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  on ping {\n    spawn Shot(hp: 9) in shots\n  }\n  spawn G\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 2);
    assert_eq!(vars(&r, &["fin", "hits"]), [1, 1]);
    assert_eq!(shots(&r[1]), [(0, 1, 9)]);
}

/// A trail's `cut` body spawns into the full pool whose oldest member is
/// the trail's owner: the trail dies after the body, running nothing past
/// the `cut` (a `cut` in a race branch is not built, so no `finally`
/// encloses it; an `emit` in the body reaches no handler, every other
/// trail being suspended).
#[test]
fn a_cut_body_spawns() {
    let src = "var after: u8 = 0\nvar later: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  if hp == 1 {\n    cut {\n      spawn Shot(hp: 9) in shots\n      later = 1\n    }\n    after = 1\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 5);
    assert_eq!(vars(&r, &["after", "later"]), [0, 0]);
    assert_eq!(shots(r.last().expect("a record")), [(0, 1, 9)]);
}

/// Sound: a `finally` may not `spawn` or `emit` (D-FINALLY-EFFECT), so a
/// replaced member's `finally`, which runs with its old fields in the slot
/// after the new member took it, never recycles a slot itself.
#[test]
fn a_finally_that_spawns_is_refused() {
    let src = format!(
        "{HEAD}actor Shot 8x8 {{\n  race {{\n    wait 9\n  }} with {{\n    wait 9\n  }} finally {{\n    spawn Shot() in shots\n  }}\n}}\n\
         pool shots: Shot[1] recycle\nscene S {{\n  spawn Shot() in shots\n  loop {{ yield }}\n}}\nstart S\n"
    );
    crate::support::not_run(&parse_clean("t.ldh", &src), "D-FINALLY-EFFECT");
}
