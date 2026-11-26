//! Leaf 2pEmZm: the actor-model forms past a `kill` of the actor's own
//! slot, built through gbcli and compared with the interpreter tick by
//! tick. A `kill` of another actor marks its slot kill-pending (patterns.md
//! §8, bit 6), so the walk, `emit`'s dispatch, phase 4 and a `for` pass it
//! over until phase 5 frees it (04 ▸ 3); a trail whose own slot its code
//! killed (through a reference to itself, or a handler an `emit` entered)
//! stops at the statement, as the interpreter's does (exec.rs ▸ run).

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, ticks};

/// Scene code kills pool members from a handler two `emit`s deep: the
/// outer emitter, whose own slot it killed, stops after its `emit`, and
/// its later trail is passed over that tick (the walk's kill test).
const FROM_SCENE: &str = r#"game KillScene { target: dmg, edition: 1 }
var after: u8 = 0
var mid: u8 = 0
var seen: u8 = 0
var t: u8 = 0
actor E 8x8 {
  n: u8 = 0
  every frame {
    n += 1
    if n == 3 {
      emit boom
      after += 1
    }
  }
  loop {
    seen += 1
    yield
  }
}
pool es: E[2]
scene S {
  on boom {
    emit bang
    mid += 1
  }
  on bang {
    for e in es {
      if e.n >= 3 { kill e }
    }
  }
  spawn E() in es
  wait 1
  spawn E() in es
  loop {
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_from_scene_code_stops_the_killed_emitter() {
    must_agree("kill-scene", FROM_SCENE, &ticks(8));
}

/// Kills of other kinds: a single kind by its name, behind its killer in
/// the walk (so its turn that tick is passed over), pool members through
/// a `for` item, and phase 4's `on hit` binder, after which the killer
/// still enters its remaining handlers for the pair and the killed side
/// enters none (Revision 310).
const OTHER_KINDS: &str = r#"game KillKinds { target: dmg, edition: 1 }
var boss_ticks: u8 = 0
var shot_ticks: u8 = 0
var hits_after: u8 = 0
var b_hits: u8 = 0
var t: u8 = 0
actor Hunter 8x8 {
  k: u8 = 0
  loop {
    k += 1
    if k == 3 && Boss.alive { kill Boss }
    for s in shots {
      if s.life == 4 { kill s }
    }
    yield
  }
}
actor Boss 8x8 {
  loop {
    boss_ticks += 1
    yield
  }
}
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    shot_ticks += 1
  }
}
pool shots: Shot[3]
actor A 8x8 {
  on hit B as b { kill b }
  on hit B as b { hits_after += 1 }
}
actor B 8x8 {
  on hit A { b_hits += 1 }
}
scene S {
  spawn Hunter()
  spawn Boss()
  spawn Shot() in shots
  wait 1
  spawn Shot() in shots
  spawn A(pos: (8, 8))
  spawn B(pos: (10, 8))
  loop {
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kills_of_other_kinds_agree_with_the_interpreter() {
    must_agree("kill-kinds", OTHER_KINDS, &ticks(9));
}

/// A member's `for` over its own pool kills every other member but one,
/// itself among them when it runs first: its trail stops at that `kill`
/// (leaving the loop), so the member after it is killed only by the next
/// one, and the killed members' later trails are passed over.
const SAME_KIND: &str = r#"game KillSame { target: dmg, edition: 1 }
var after: u8 = 0
var later: u8 = 0
actor Rock 8x8 {
  id: u8 = 0
  age: u8 = 0
  every frame {
    age += 1
    if age == 3 {
      for r in rocks {
        if r.id != 1 { kill r }
      }
      after += 1
    }
  }
  loop {
    later += 1
    yield
  }
}
pool rocks: Rock[3]
scene S {
  spawn Rock(id: 0) in rocks
  spawn Rock(id: 1) in rocks
  spawn Rock(id: 2) in rocks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_of_its_own_slot_through_a_for_item_stops_the_trail() {
    must_agree("kill-same", SAME_KIND, &ticks(7));
}

/// A `kill` in K1's routines, of another kind's actor only (its callers'
/// own actors are never its victims, so no caller stops in the call): a
/// `proc` called in an expression and one called as a statement, from an
/// actor and from the scene.
const IN_PROC: &str = r#"game KillProc { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
var f_ticks: u8 = 0
proc zap(e: F) -> u8 {
  kill e
  return 3
}
proc cull(e: F, at: u8) {
  if e.age >= at { kill e }
}
actor F 8x8 {
  age: u8 = 0
  every frame {
    age += 1
    f_ticks += 1
  }
}
pool fs: F[3]
actor E 8x8 {
  t: u8 = 0
  every frame {
    t += 1
    if t == 3 {
      for f in fs {
        v = zap(f)
      }
      after += 1
    }
  }
}
scene S {
  spawn F() in fs
  spawn E()
  loop {
    spawn F() in fs
    for f in fs { cull(f, 4) }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_in_a_proc_of_another_kinds_actor_agrees_with_the_interpreter() {
    must_agree("kill-proc", IN_PROC, &ticks(9));
}

/// A destructuring `let` binds after every value is evaluated, so a swap
/// through one reads both old values (04 §5); in scene code and in an
/// actor's code.
const DESTRUCTURE: &str = r#"game Destructure { target: dmg, edition: 1 }
var a: u8 = 1
var b: u8 = 2
var w: u16 = 300
var s: i8 = -3
actor P 8x8 {
  n: u8 = 5
  every frame {
    let (m, k) = (n + 1, a)
    n = k
    a = m
  }
}
scene S {
  spawn P()
  every frame {
    let (x, y, z) = (b, a, w + 1)
    a = x
    b = y
    w = z
    let (q, r) = (s, s +% 1)
    s = r
    if q > 0 { b +%= 1 }
  }
}
start S
"#;

#[test]
fn a_destructuring_let_agrees_with_the_interpreter() {
    must_agree("destructure", DESTRUCTURE, &ticks(6));
}

/// A reference kept in a `var` (alone and in a record) across scene
/// changes: a restart of its scene and a `goto` into another whose
/// actor takes the same slot. Every scene start empties a `var`'s
/// references (Errata 161), as the interpreter's references of an older
/// scene read `none` (ldh-interp memory.rs ▸ resolve's epoch).
const VAR_GOTO: &str = r#"game VarGoto { target: dmg, edition: 1 }
actor Ball 8x8 {
  n: u8 = 1
  loop { yield }
}
pool balls: Ball[1]
record Holder { b: Ball?, k: u8 }
var r: Ball? = none
var cur: Ball? = none
var h: Holder = Holder(b: none, k: 0)
var kept: bool = false
var by_ne: bool = true
var h_ne: bool = true
var matched: bool = true
var n_read: u8 = 0
var round: u8 = 0
proc look() {
  by_ne = r != none
  h_ne = h.b != none
  matched = r == cur
  if let x = r { n_read = x.n } else { n_read = 0 }
}
scene S {
  look()
  round += 1
  spawn Ball(n: round) in balls
  wait 1
  for b in balls {
    r = b
    h.b = b
  }
  h.k = round
  kept = r != none
  look()
  wait 1
  if round < 2 { goto S }
  goto T
}
scene T {
  look()
  spawn Ball(n: 9) in balls
  wait 1
  look()
  for b in balls { cur = b }
  look()
  r = cur
  wait 1
  look()
  wait 10
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_vars_reference_reads_none_after_a_scene_change() {
    must_agree("var-goto", VAR_GOTO, &ticks(10));
}

/// The same where an actor can end, so a reference keeps its generation
/// (refs.rs ▸ RefForm::Checked).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_vars_checked_reference_reads_none_after_a_scene_change() {
    let src = crate::support::mutate(
        VAR_GOTO,
        "scene T {\n  look()\n",
        "actor Dust 8x8 { kill }\nscene T {\n  spawn Dust()\n  look()\n",
    );
    must_agree("var-goto-checked", &src, &ticks(10));
}

/// A reference kept in an actor's field (its slot's address and the
/// generation it saw, refs.rs): each hunter kills its prey through it.
const STORED: &str = r#"game KillStored { target: dmg, edition: 1 }
var kills: u8 = 0
var t: u8 = 0
actor Hunter 8x8 {
  prey: Rock
  wait 2
  kill prey
  kills += 1
  loop { yield }
}
actor Rock 8x8 {
  age: u8 = 0
  every frame { age += 1 }
}
pool rocks: Rock[2]
pool hunters: Hunter[2]
scene S {
  spawn Rock() in rocks
  spawn Rock() in rocks
  wait 1
  for r in rocks { spawn Hunter(prey: r) in hunters }
  loop {
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_through_a_stored_reference_agrees_with_the_interpreter() {
    must_agree("kill-stored", STORED, &ticks(8));
}

/// A stale reference: the second hunter's prey was killed and freed a
/// tick before its own `kill`. The interpreter stops there (the dead-actor
/// debug check); the ROM makes no debug checks (patterns.md), so it agrees
/// tick by tick up to the stop and its `kill` of a reference that reads
/// `none` does nothing (refs.rs ▸ live_branch).
const STALE: &str = r#"game KillStale { target: dmg, edition: 1 }
var kills: u8 = 0
actor Hunter 8x8 {
  prey: Rock
  late: bool = false
  wait 2
  if late { wait 2 }
  kill prey
  kills += 1
  loop { yield }
}
actor Rock 8x8 {
  age: u8 = 0
  every frame { age += 1 }
}
pool rocks: Rock[1]
pool hunters: Hunter[2]
scene S {
  spawn Rock() in rocks
  wait 1
  for r in rocks {
    spawn Hunter(prey: r) in hunters
    spawn Hunter(prey: r, late: true) in hunters
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_through_a_stale_reference_stops_the_interpreter_where_the_rom_agrees() {
    let parses = vec![ldh_syntax::check("stale.ldh", STALE)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let input = |n| Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    // The late hunter's kill runs at tick 6 (spawned in tick 1, live from
    // tick 2, two waits of 2): the run of 7 ticks stops there.
    let e = ldh_interp::trace(&checked, &input(7)).expect_err("the stale kill stops");
    assert!(format!("{e:?}").contains("DeadActor"), "{e:?}");
    ldh_interp::trace(&checked, &input(6)).expect("the ticks before it run");
    must_agree("kill-stale", STALE, &ticks(6));
}
