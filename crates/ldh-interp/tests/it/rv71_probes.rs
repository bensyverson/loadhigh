//! Review rv71's interpreter probes of 05ccdbdf (records, `match`, tasks
//! and `await`, named `suspend`, recycling pools). Its red probes (F1 to
//! F4) pass since leaf oijvPJ.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

/// The `hp` of each live `Shot`, by slot.
fn shot_hps(r: &TraceRecord) -> Vec<(u8, u8, i64)> {
    let mut v: Vec<_> = r
        .actors
        .iter()
        .filter(|a| a.kind == "Shot")
        .map(|a| (a.slot, a.generation, a.fields["hp"]))
        .collect();
    v.sort();
    v
}

const SHOTS: &str = "actor Shot 8x8 {\n  hp: u8 = 0\n  loop { yield }\n}\n\
                     pool shots: Shot[1] recycle\n";

/// Sound: `s.hp = await t()` through a local of a recycled kind is
/// D-REF-ACROSS-WAIT, so its place is never held across the task's waits.
#[test]
fn rv71_await_into_a_pooled_locals_field_is_refused() {
    let src = format!(
        "{HEAD}{SHOTS}task idle() -> u8 {{\n  wait 2\n  return 77\n}}\n\
         scene S {{\n  spawn Shot(hp: 1) in shots\n  yield\n  \
         if let s = shots.first {{\n    s.hp = await idle()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    crate::support::not_run(&parse_clean("t.ldh", &src), "D-REF-ACROSS-WAIT");
}

/// Sound: `xs[k] = await t()` runs the task first and reads the place after
/// it, its index included (04 ▸ 6, Revisions 100 and 144): the desugarer
/// hoists the `await` into a hidden local, so task.rs ▸ await_into, which
/// resolves its place first, is not what runs here.
#[test]
fn rv71_await_reads_its_place_after_the_task() {
    let src = "var k: u8 = 0\nvar a: u8 = 0\nvar b: u8 = 0\nvar xs: u8[2] = [0, 0]\n\
               task t() -> u8 {\n  k = 1\n  yield\n  return 7\n}\n\
               scene S {\n  xs[k] = await t()\n  a = xs[0]\n  b = xs[1]\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 3).unwrap_or_else(|e| panic!("{e:?}"));
    let x = r.last().expect("a record");
    assert_eq!((x.vars["a"], x.vars["b"]), (0, 7));
}

/// rv71 F2: the walk lists its owners by slot at the start of phase 3
/// (scheduler.rs ▸ logic) and `turn` does not test `live`. Before
/// recycling no slot changed hands mid-tick; now a recycling spawn by an
/// owner earlier in the walk puts a reserved member in a listed slot, and
/// its handlers run in the tick it was spawned, which 04 ▸ 3 forbids
/// ("for the rest of the tick the slot is reserved, so the walk, `for`,
/// `emit` and phase 4 pass over it"; a new member's "handlers and script
/// run from the next tick").
#[test]
fn rv71_f2_a_recycled_slots_new_member_runs_this_tick() {
    let src = "var n: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  every frame {\n    if hp == 2 {\n      n += 1\n    }\n  }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  yield\n  spawn Shot(hp: 2) in shots\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 3).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(shot_hps(&r[1]), [(0, 1, 2)]);
    let n: Vec<i64> = r.iter().map(|x| x.vars["n"]).collect();
    assert_eq!(
        n,
        [0, 0, 1],
        "the new member's handler ran in its spawn tick"
    );
}

/// Sound: a task's `inout` parameter is D-INOUT-IN-TASK, so task.rs's
/// `Arg::Inout` arm (an alias held across the task's waits) is never
/// reached by a checked program.
#[test]
fn rv71_task_inout_is_refused() {
    let src = format!(
        "{HEAD}{SHOTS}task bump(inout h: u8) {{\n  wait 2\n  h = 99\n}}\n\
         scene S {{\n  spawn Shot(hp: 1) in shots\n  yield\n  \
         if let s = shots.first {{\n    await bump(&s.hp)\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    crate::support::not_run(&parse_clean("t.ldh", &src), "D-INOUT-IN-TASK");
}

/// rv71 F1: a recycling spawn whose oldest member is not the spawner but an
/// actor up the stack (its trail ran the `emit` whose handler spawns) is
/// question 430's case by another path: the guard tests only the running
/// owner, so the emitter's trail, `Running` and so not aborted, goes on in
/// the slot the new member took, reading the new member's fields, and is
/// then stored as the new member's trail.
#[test]
fn rv71_f1_recycling_the_emitter_up_the_stack() {
    let src = "var seen: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  yield\n  if hp == 1 {\n    emit ping\n    seen = hp\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  on ping {\n    spawn Shot(hp: 9) in shots\n  }\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    match outcome(src, 4) {
        // The design's reading (question 430 (a)) stops the old trail at
        // the statement; the interpreter's own for the spawner is to stop
        // with Unsupported. Either way the old trail never reads hp 9.
        Ok(r) => {
            let x = r.last().expect("a record");
            assert_eq!(x.vars["seen"], 0, "the old trail read the new member");
        }
        Err(RunError::Unsupported(_)) => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// rv71 F2, `emit`'s side: the emit walk also lists its owners by slot
/// when it starts (scheduler.rs ▸ emit_walk), and `enterable` does not
/// test `live`, so a handler that recycles a member later in the list
/// has the new, reserved member's `on` handler entered in its spawn tick.
#[test]
fn rv71_f2_an_emit_enters_a_recycled_slots_new_member() {
    let src = "var n: u8 = 0\n\
               actor G 8x8 {\n  on ping {\n    spawn Shot(hp: 2) in shots\n  }\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  on ping {\n    if hp == 2 {\n      n += 1\n    }\n  }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn G\n  spawn Shot(hp: 1) in shots\n  yield\n  emit ping\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 2).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(shot_hps(&r[1]), [(0, 1, 2)]);
    assert_eq!(r[1].vars["n"], 0, "the new member's handler was entered");
}

/// Sound: a `finally` inside an awaited task runs once when the race
/// branch awaiting it loses, with the task's own locals in scope.
#[test]
fn rv71_a_tasks_finally_runs_once_when_its_awaiter_is_aborted() {
    let src = "var n: u8 = 0\nvar got: u8 = 0\n\
               task t(k: u8) {\n  let j = k + 1\n  race {\n    wait 9\n  } with {\n    wait 9\n  } finally {\n    n += 1\n    got = j\n  }\n}\n\
               scene S {\n  race {\n    await t(4)\n  } with {\n    wait 2\n  }\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 5).unwrap_or_else(|e| panic!("{e:?}"));
    let n: Vec<(i64, i64)> = r.iter().map(|x| (x.vars["n"], x.vars["got"])).collect();
    assert_eq!(n, [(0, 0), (0, 0), (1, 5), (1, 5), (1, 5)]);
}

/// rv71 F3: phase 4 is skipped whenever any suspension is in force
/// (scheduler.rs ▸ logic, `if exec.world.suspension.is_none()`), so a
/// `suspend B { … }` stops `on hit` between kinds it does not name, which
/// 04 ▸ 5 leaves running ("`suspend walkers, shots { }` freezes named
/// pools or kinds"); each entry already tests the freeze (`enterable`).
#[test]
fn rv71_f3_a_named_suspend_keeps_other_kinds_hits() {
    let src = "var n: u8 = 0\n\
               actor A 8x8 {\n  on hit C {\n    n += 1\n  }\n}\n\
               actor C 8x8 {\n}\n\
               actor B 8x8 {\n}\n\
               scene S {\n  spawn A(pos: (0, 0))\n  spawn C(pos: (2, 2))\n  spawn B(pos: (80, 80))\n  yield\n  \
               suspend B {\n    wait 3\n  }\n  loop { yield }\n}\nstart S\n";
    let n = |src: &str| -> Vec<i64> {
        let r = outcome(src, 4).unwrap_or_else(|e| panic!("{e:?}"));
        r.iter().map(|x| x.vars["n"]).collect()
    };
    // The control: with no suspension A and C collide every tick.
    let control = src.replace("suspend B {\n    wait 3\n  }", "wait 3");
    assert_eq!(n(&control), [0, 1, 2, 3]);
    assert_eq!(
        n(src),
        [0, 1, 2, 3],
        "A and C, not named, stopped colliding"
    );
}

/// rv71 F4: `World::frozen` tests a named suspension's bit set with
/// `mask >> group & 1`, and `suspended_groups` refuses only a *named*
/// kind's group past 64. With 65 walk groups and `suspend K0`, the test of
/// group 64 shifts a `u64` by 64: a panic in a debug build, and in a
/// release build a shift by 0 that reads K0's bit and freezes K64.
#[test]
fn rv71_f4_a_named_suspend_with_65_walk_groups() {
    let mut src = String::from("var n: u8 = 0\n");
    for i in 0..64 {
        src.push_str(&format!("actor K{i} 8x8 {{\n}}\n"));
    }
    src.push_str("actor K64 8x8 {\n  every frame { n += 1 }\n}\n");
    src.push_str(
        "scene S {\n  spawn K0\n  spawn K64\n  yield\n  suspend K0 {\n    wait 3\n  }\n  loop { yield }\n}\nstart S\n",
    );
    let run = std::panic::catch_unwind(|| outcome(&src, 4));
    let r = run
        .expect("frozen() panicked: shift past 63")
        .unwrap_or_else(|e| panic!("{e:?}"));
    let n: Vec<i64> = r.iter().map(|x| x.vars["n"]).collect();
    assert_eq!(n, [0, 1, 2, 3], "K64, not named, was frozen");
}

/// rv71 F2, phase 4's side (leaf oijvPJ): `collisions` lists its owners
/// when it starts, so an `on hit` that recycles the other side's slot had
/// the new, reserved member's `on hit` entered as the pair's second side,
/// in its spawn tick. Each tick G recycles the Shot it touches, so a
/// member with `hp` 2 never lives through a phase 4 and never counts.
#[test]
fn rv71_f2_phase_4_enters_no_recycled_slots_new_member() {
    let src = "var n: u8 = 0\n\
               actor G 8x8 {\n  on hit Shot {\n    spawn Shot(hp: 2) in shots\n  }\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  on hit G {\n    if hp == 2 {\n      n += 1\n    }\n  }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn G\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 4).unwrap_or_else(|e| panic!("{e:?}"));
    let n: Vec<i64> = r.iter().map(|x| x.vars["n"]).collect();
    assert_eq!(n, [0, 0, 0, 0], "the new member's on hit was entered");
}

/// rv71 suspected (leaf oijvPJ): a hitbox wider than its sprite, which the
/// checker accepts, is centered as the S2 prototype centers it, by floor
/// division (`(sw - w) // 2`): `hitbox 11x8` in 8x8 sits at x -2, so at
/// (10, 0) it spans x 8 to 18 and touches an 8x8 at (1, 0), which ends at
/// x 8 (model.rs rounded toward zero, x -1, and missed).
#[test]
fn oijvpj_a_hitbox_wider_than_its_sprite_centers_by_floor() {
    let src = "var n: u8 = 0\n\
               actor A 8x8 hitbox 11x8 {\n  on hit B { n += 1 }\n}\n\
               actor B 8x8 {\n}\n\
               scene S {\n  spawn A(pos: (10, 0))\n  spawn B(pos: (1, 0))\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 2).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().expect("a record").vars["n"], 1);
}

/// rv71 F1's reading (leaf oijvPJ): a recycling spawn whose oldest member
/// has a trail running, the spawner itself (question 430) or an emitter up
/// the stack, stops the run naming it, since that trail's `finally` bodies
/// cannot run at the statement with the old member's fields.
#[test]
fn oijvpj_recycling_a_running_member_stops_the_run() {
    let emitter = "actor Shot 8x8 {\n  hp: u8 = 0\n  yield\n  emit ping\n  loop { yield }\n}\n\
                   pool shots: Shot[1] recycle\n\
                   scene S {\n  on ping {\n    spawn Shot(hp: 9) in shots\n  }\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let spawner = "actor Shot 8x8 {\n  hp: u8 = 0\n  yield\n  spawn Shot(hp: 9) in shots\n  loop { yield }\n}\n\
                   pool shots: Shot[1] recycle\n\
                   scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    for src in [emitter, spawner] {
        match outcome(src, 3) {
            Err(RunError::Unsupported(u)) => {
                assert!(u.what.contains("whose trail is running"), "{u:?}");
                assert_eq!(u.at, "spawn Shot(hp: 9) in shots");
            }
            other => panic!("{other:?}"),
        }
    }
}

/// A replaced member that is waiting, not running, dies at the statement:
/// its trail's `finally` runs there, before the spawner's next statement
/// (04 ▸ 3, Revision 21).
#[test]
fn oijvpj_a_waiting_replaced_members_finally_runs_at_the_spawn() {
    let src = "var n: u8 = 0\nvar seen: u8 = 0\n\
               actor Shot 8x8 {\n  race {\n    wait 99\n  } with {\n    wait 99\n  } finally {\n    n += 1\n  }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot() in shots\n  yield\n  yield\n  spawn Shot() in shots\n  seen = n\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 3).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().expect("a record").vars["seen"], 1);
}
