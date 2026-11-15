//! Rules of 04 that no frozen trace pins, each on a small program: the
//! S2 prototype's cases outside the fixtures (test_interp_keys.py,
//! test_interp_r19.py ▸ PhaseFourEntriesTestTheFreeze and
//! AliveIsFalseOnceKilled) and the timers, edges and memory rules.

use ldh_ir::Button::{self, A, Down, Left, Right, Up};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn records(source: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", source);
    run(&files, &input(ticks, keys)).unwrap_or_else(|e| panic!("{e:?}"))
}

/// `var` `name` after each tick.
fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

const LATCH: &str = "var u: u8 = 0\nvar d: u8 = 0\nvar l: u8 = 0\nvar r: u8 = 0
var pu: u8 = 0\nvar ru: u8 = 0
scene S {
  every frame {
    u = 0
    d = 0
    l = 0
    r = 0
    pu = 0
    ru = 0
    if held.up { u = 1 }
    if held.down { d = 1 }
    if held.left { l = 1 }
    if held.right { r = 1 }
    if pressed.up { pu = 1 }
    if released.up { ru = 1 }
  }
  loop { yield }
}
start S
";

fn latched(keys: &[Button]) -> [i64; 4] {
    let r = records(&format!("{HEAD}{LATCH}"), 1, &[(0, keys)]);
    ["u", "d", "l", "r"].map(|n| r[0].vars[n])
}

#[test]
fn up_with_down_reads_as_neither() {
    assert_eq!(latched(&[Up, Down]), [0, 0, 0, 0]);
}

#[test]
fn left_with_right_reads_as_neither() {
    assert_eq!(latched(&[Left, Right]), [0, 0, 0, 0]);
}

#[test]
fn one_masked_pair_keeps_the_other_axis() {
    assert_eq!(latched(&[Up, Left, Right]), [1, 0, 0, 0]);
    assert_eq!(latched(&[Up, Down, Down, Up]), [0, 0, 0, 0]);
    assert_eq!(latched(&[Down, Right]), [0, 1, 0, 1]);
}

/// Edges come from the masked samples (test_interp_keys.py): Up then Up
/// with Down releases Up.
#[test]
fn edges_come_from_the_masked_samples() {
    let r = records(
        &format!("{HEAD}{LATCH}"),
        3,
        &[(0, &[Up]), (1, &[Up, Down]), (2, &[Up])],
    );
    assert_eq!(var(&r, "pu"), [1, 0, 1]);
    assert_eq!(var(&r, "ru"), [0, 1, 0]);
}

/// A frozen trail's `wait N` entered in an earlier tick does not count down
/// while frozen (04 ▸ 5): P's `wait 4` from tick 5 is due at 9, frozen in
/// ticks 6 and 7, so due at 11.
#[test]
fn a_frozen_wait_does_not_count_down() {
    let src = format!(
        "{HEAD}var n: u8 = 0
actor P 8x8 {{
  loop {{
    wait 4
    n += 1
  }}
}}
scene S {{
  on press a {{
    suspend others {{ wait 2 }}
  }}
  spawn P
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 13, &[(6, &[A]), (7, &[])]);
    assert_eq!(var(&r, "n")[4..13], [0, 1, 1, 1, 1, 1, 1, 2, 2]);
}

/// Without the press nothing freezes, and the same wait is due every 4.
#[test]
fn an_unfrozen_wait_counts_every_tick() {
    let src = format!(
        "{HEAD}var n: u8 = 0
actor P 8x8 {{
  loop {{
    wait 4
    n += 1
  }}
}}
scene S {{
  spawn P
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 10, &[]);
    assert_eq!(var(&r, "n")[4..10], [0, 1, 1, 1, 1, 2]);
}

/// Rulings ▸ Twenty-second round 2: a `suspend others` reached in an `on
/// hit` freezes that tick's later `on hit` entries.
#[test]
fn later_on_hit_entries_are_frozen() {
    let src = format!(
        "{HEAD}var late: u8 = 0\nvar done: u8 = 0
actor Box 8x8 {{
  id: u8 = 0
  on hit Box as o {{
    if id == 1 && done == 0 {{
      done = 1
      suspend others {{ wait 2 }}
    }} else {{
      late += 1
    }}
  }}
}}
pool bs: Box[3]
scene S {{
  spawn Box(id: 1) in bs
  spawn Box(id: 2) in bs
  spawn Box(id: 3) in bs
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 2, &[]);
    assert_eq!(var(&r, "late"), [0, 0]);
}

/// Rulings ▸ Twenty-second round 3: `Kind.alive` reads false for an actor
/// killed this tick.
#[test]
fn alive_reads_false_once_killed() {
    let src = format!(
        "{HEAD}var seen: u8 = 0\nvar before: u8 = 0
actor Solo 8x8 {{
  on press a {{ kill }}
}}
actor Watch 8x8 {{
  every frame {{
    if Solo.alive {{ before = 1 }}
  }}
  on press a {{
    if Solo.alive {{ seen = 1 }}
  }}
}}
scene S {{
  spawn Solo
  spawn Watch(pos: (100, 100))
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 7, &[(5, &[A]), (6, &[])]);
    assert_eq!(var(&r, "seen"), [0; 7]);
    assert_eq!(var(&r, "before")[1], 1);
}

/// `every N` first fires N ticks after its owner starts (04 ▸ 3).
#[test]
fn every_n_first_fires_n_ticks_after_the_owner_starts() {
    let src = format!(
        "{HEAD}var n: u8 = 0\nscene S {{\n  every 3 {{ n += 1 }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 8, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 1, 1, 2, 2]);
}

/// `when c` fires on the edge from false to true, and the edge starts
/// false, so a condition true at the owner's first turn fires there (04 ▸
/// 3).
#[test]
fn when_fires_on_each_rising_edge() {
    let src = format!(
        "{HEAD}var x: u8 = 1\nvar n: u8 = 0
scene S {{
  on press a {{
    if x == 1 {{ x = 0 }} else {{ x = 1 }}
  }}
  when x == 1 {{ n += 1 }}
  loop {{ yield }}
}}
start S
"
    );
    // x: 1 from the start; 0 at tick 2; 1 again at tick 4.
    let r = records(&src, 6, &[(2, &[A]), (3, &[]), (4, &[A]), (5, &[])]);
    assert_eq!(var(&r, "n"), [1, 1, 1, 1, 2, 2]);
}

#[test]
fn a_wait_release_resumes_on_the_release() {
    let src = format!(
        "{HEAD}var n: u8 = 0
scene S {{
  on press a {{
    wait release a
    n = 1
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 5, &[(1, &[A]), (3, &[])]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 1]);
}

/// An `inout` parameter writes its caller's place; a by-value one is a
/// copy; a `fn`'s result is its return type (03 ▸ Callables). `v * 2` is
/// a `u8` since the hard line, so `twice` widens first (leaf `hQIjWV`:
/// `200 * 2` in `u8` is the overflow debug check).
#[test]
fn inout_writes_the_callers_place() {
    let src = format!(
        "{HEAD}var a: u8 = 5\nvar b: u8 = 7\nvar c: u16 = 0
proc bump(inout x: u8, y: u8) {{
  x += y
}}
fn twice(v: u8) -> u16 {{
  return (v as u16) * 2
}}
scene S {{
  bump(&a, b)
  c = twice(200)
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 1, &[]);
    assert_eq!(
        (r[0].vars["a"], r[0].vars["b"], r[0].vars["c"]),
        (12, 7, 400)
    );
}

/// An `inout` argument may overlap a global the callee reads when the
/// callee never writes through its parameter (question 524 (b)): both
/// names read the caller's one place.
#[test]
fn an_inout_the_callee_never_writes_reads_the_global_it_names() {
    let src = format!(
        "{HEAD}var a: u8 = 5\nvar g: u8 = 0
proc p(inout r: u8) {{
  g = a + r
}}
scene S {{
  p(&a)
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 1, &[]);
    assert_eq!((r[0].vars["a"], r[0].vars["g"]), (5, 10));
}

/// A kill bumps the slot's generation in phase 5 (04 ▸ 3 ▸ Lifecycle), so
/// the next actor in the slot has generation 1. (The S2 prototype never
/// bumps one; no frozen trace reuses a slot.)
#[test]
fn a_reused_slot_has_the_next_generation() {
    let src = format!(
        "{HEAD}actor K 8x8 {{
  on press a {{ kill }}
}}
pool ks: K[2]
scene S {{
  on press b {{ spawn K in ks }}
  spawn K in ks
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 4, &[(1, &[A]), (2, &[ldh_ir::Button::B]), (3, &[])]);
    let gens = |t: usize| -> Vec<(u8, u8)> {
        r[t].actors.iter().map(|a| (a.slot, a.generation)).collect()
    };
    assert_eq!(gens(0), [(0, 0)]);
    assert_eq!(gens(1), []);
    assert_eq!(gens(2), [(0, 1)]);
}

/// `goto` the current scene restarts it with its fields at their defaults
/// and its pools empty (04 ▸ 3 ▸ Lifecycle).
#[test]
fn goto_restarts_the_scene() {
    let src = format!(
        "{HEAD}actor K 8x8 {{\n}}
pool ks: K[2]
scene S {{
  x: u8 = 3
  on press a {{
    x = 9
    goto S
  }}
  spawn K in ks
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 3, &[(1, &[A]), (2, &[])]);
    assert_eq!(r[1].scene_fields["x"], 3);
    assert_eq!(r[1].pools["ks"], 0);
    assert_eq!(r[2].pools["ks"], 1);
}

/// A `wait release` entered by an `emit` ahead of its record waits for a
/// later tick's release, as `wait press` does (rulings ▸ Nineteenth round
/// 4, by analogy: an edge belongs to its tick; open question 240).
#[test]
fn a_wait_release_entered_ahead_waits_for_a_later_release() {
    let src = format!(
        "{HEAD}var n: u8 = 0
actor Late 8x8 {{
  on go {{
    wait release a
    n = 1
  }}
}}
scene S {{
  on press b {{ emit go }}
  spawn Late
  loop {{ yield }}
}}
start S
"
    );
    let b = ldh_ir::Button::B;
    let r = records(&src, 6, &[(1, &[A]), (2, &[b]), (3, &[A]), (4, &[])]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 1]);
}

/// A `when` handler that is waiting still tracks its condition at its turn,
/// so the edge it fires on is the condition's last change: false at the
/// turn it finishes and true at the next is a rise (04 ▸ 2: a waiting
/// handler's trigger is ignored, not queued; open question 241).
#[test]
fn a_when_handler_tracks_its_edge_while_it_waits() {
    let src = format!(
        "{HEAD}var x: u8 = 1\nvar n: u8 = 0
scene S {{
  on press a {{ x = 0 }}
  on press b {{ x = 1 }}
  when x == 1 {{
    n += 1
    wait 3
  }}
  loop {{ yield }}
}}
start S
"
    );
    let b = ldh_ir::Button::B;
    let r = records(&src, 6, &[(2, &[A]), (3, &[]), (4, &[b]), (5, &[])]);
    assert_eq!(var(&r, "n"), [1, 1, 1, 1, 2, 2]);
}

/// Locals: a typed `let` converts to its type, a `var` local is written,
/// and a `let … else` on a full pool runs its `else`.
#[test]
fn locals_hold_their_values() {
    let src = format!(
        "{HEAD}var n: u16 = 0\nvar full: u8 = 0
actor K 8x8 {{\n}}
pool ks: K[1]
scene S {{
  let k: u8 = 200
  var m: u16 = 0
  m = k as u16 + 100
  n = m
  spawn K in ks
  let b = spawn K in ks else {{
    full = 1
    goto S
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 1, &[]);
    assert_eq!((r[0].vars["n"], r[0].vars["full"]), (300, 1));
}
