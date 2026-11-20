//! Review rv186's probes of ec7c6626 (a spawner killed by a spawn's
//! defaults stops at the end of the statement holding the spawn), each
//! built and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

const PRESS: &str = r#"{"ticks": 5, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

/// `E`, the one actor of pool `es`, runs `BODY` when A is pressed. `K`'s
/// default kills it through the pool; `Q`'s default runs code that kills
/// nobody.
const KILLER: &str = r#"game Rv186 { target: dmg, edition: 1 }
var after: u8 = 0
var fin: u8 = 0
var g: u8 = 5
var v: u8 = 0
var other: u8 = 0
pool es: E[1]
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
proc bump() -> u8 {
  g += 1
  return g
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
actor Q 8x8 {
  x: u8 = bump()
  loop { yield }
}
record R { b: u8 = note() }
proc note() -> u8 {
  g = 9
  emit ping
  g = 10
  return 1
}
actor KQ 8x8 {
  q: R = R(b: 2)
  x: u8 = doom()
  loop { yield }
}
actor W 8x8 {
  loop { yield }
}
pool ws: W[2]
actor E 8x8 {
  on press a {
    BODY
  }
  loop { yield }
}
scene S {
  on ping {
    other += 1
  }
  spawn W in ws
  spawn W in ws
  spawn E in es
  loop { yield }
}
start S
"#;

fn killer(body: &str) -> String {
    KILLER.replace("BODY", body)
}

/// The stop taken on entry to the `if let`'s body runs the race's
/// `finally`, whose own statements repeat the entry test (the spawn's
/// depth is still pending), read the slot as dead and end the trail
/// before `fin` is set; the interpreter runs the whole `finally`.
#[test]
#[ignore = "red probe: review rv186 F1"]
fn rv186_f1_if_let_spawn_kill_in_a_race_runs_the_whole_finally() {
    let src = killer(
        "race {
      if let k = spawn K {
        v = 2
      }
      after = 1
      wait 5
    } with {
      other = 1
      wait 9
    } finally {
      fin = after + 7
    }",
    );
    must_agree("rv186-iflet-finally", &src, PRESS);
}

/// The same test inside a `finally` run by a `kill self` nested in the
/// body of an `if let` whose spawn killed nobody.
#[test]
#[ignore = "red probe: review rv186 F1"]
fn rv186_f1_kill_self_under_a_spawning_if_let_runs_the_whole_finally() {
    let src = killer(
        "if let q = spawn Q {
      race {
        kill self
      } with {
        wait 9
      } finally {
        fin = 4
      }
    }",
    );
    must_agree("rv186-iflet-killself-finally", &src, PRESS);
}

/// Control: the same `kill self` race with no spawning statement around.
#[test]
fn rv186_control_kill_self_race_runs_its_finally() {
    let src = killer(
        "race {
        kill self
      } with {
        wait 9
      } finally {
        fin = 4
      }",
    );
    must_agree("rv186-killself-finally", &src, PRESS);
}

/// A spawn's argument, run after the defaults that killed the spawner,
/// calls a placed proc through a record's default: the interpreter runs
/// the proc whole (its own `run` starts with the slot already killed, so
/// it goes on), assigns the argument and stops the spawner at the
/// statement's end; the ROM's stop test after the proc's `emit` reads the
/// slot as dead and ends the trail there (g 9, not 10; `KQ.q.b` 2, not 1).
#[test]
#[ignore = "red probe: review rv186 F2"]
fn rv186_f2_a_spawn_argument_proc_after_a_killing_default_runs_whole() {
    must_agree(
        "rv186-arg-proc",
        &killer("spawn KQ(q: R())\n    after = 1"),
        PRESS,
    );
}

/// F5: a say that shows 126 glyphs (125 and `{n}` of a `u16` at 7) checks
/// and runs on the interpreter, but the lowering refuses it by name, since
/// its widest (130) passes 128 (dyn_says.rs: "a say, dialog or menu text
/// with holes of more than 128 glyphs at its widest").
#[test]
#[ignore = "red probe: review rv186 F5"]
fn rv186_f5_a_say_of_126_glyphs_with_an_open_hole_builds() {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar n: u16 = 7\nscene S {{\n  messages rows 4 at row 14\n  await say \"{}{{n}}\" speed max\n  loop {{ yield }}\n}}\nstart S\n",
        "x".repeat(125)
    );
    must_agree("rv186-say-open-hole", &src, &ticks(4));
}

/// A spawn in a `for` over a pool: the stop leaves the loop.
#[test]
fn rv186_control_if_let_spawn_in_a_for_over_a_pool() {
    let src = killer(
        "for w in ws {
      if let k = spawn K {
        v += 1
      }
      after += 1
    }
    fin = 9",
    );
    must_agree("rv186-for-pool", &src, PRESS);
}

/// The fixture builds and agrees with nothing pressed.
#[test]
fn rv186_control_idle() {
    must_agree("rv186-idle", &killer("v = 1"), &ticks(3));
}
