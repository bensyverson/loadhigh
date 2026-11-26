//! Review rv128's probes of commit 745d02de (`race` lowered per
//! patterns.md T12/T13, the top-level `let` fold, operands deeper tree
//! first, text over a map): small programs built through gbcli and
//! compared with the interpreter tick by tick. Each asserts what the
//! language requires, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// A race in a loop whose third branch wins and whose join loops straight
/// back into the race, with no wait: the interpreter starts every branch
/// of the new race in the same turn (race.rs ▸ race_turn, `!started`), so
/// the second branch's `x += 1` runs in the winning tick.
const REENTER: &str = r#"game Reenter { target: dmg, edition: 1 }
var x: u8 = 0
var r: u8 = 0
scene S {
  loop {
    race {
      wait 10
    } with {
      x += 1
      wait 10
    } with {
      wait 2
      r += 1
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_race_reentered_from_a_later_winner_agrees() {
    must_agree("rv128-reenter", REENTER, &ticks(20));
}

/// The menu shape of the same: a blink loop raced against a button, the
/// whole race again at once after the button wins.
const MENU: &str = r#"game Menu { target: dmg, edition: 1 }
var blink: u8 = 0
var picks: u8 = 0
scene S {
  loop {
    race {
      loop {
        blink += 1
        yield
      }
    } with {
      wait press a
      picks += 1
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_menu_race_reentered_after_a_press_agrees() {
    let input =
        r#"{"ticks": 20, "keys": [[3, ["a"]], [5, []], [9, ["a"]], [11, []]], "pokes": []}"#;
    must_agree("rv128-menu", MENU, input);
}

/// Two races in sequence in a loop: the second's later branch wins and the
/// loop goes back to the first, whose later branch's record comes before
/// the second's in the walk.
const SEQ: &str = r#"game Seq { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
scene S {
  loop {
    race {
      wait 3
    } with {
      a += 1
      wait 9
    }
    race {
      wait 9
    } with {
      b += 1
      wait 2
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_two_races_in_sequence_in_a_loop_agree() {
    must_agree("rv128-seq", SEQ, &ticks(30));
}

/// A nested race in the first branch whose later branch wins and whose
/// join loops back into it: the inner race's later record is the one
/// running.
const INNER: &str = r#"game Inner { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  race {
    loop {
      race {
        wait 9
      } with {
        n += 1
        wait 2
      }
    }
  } with {
    wait 25
    m += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_an_inner_race_reentered_from_its_later_winner_agrees() {
    must_agree("rv128-inner", INNER, &ticks(30));
}

/// A race inside a `suspend others` body: the branches are the suspending
/// trail's own, so the suspension does not freeze them; another actor's
/// trail is frozen.
const SUSPENDED: &str = r#"game Susp { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var other: u8 = 0
actor A 8x8 {
  loop {
    other += 1
    yield
  }
}
scene S {
  spawn A()
  wait 2
  suspend others {
    race {
      wait 6
    } with {
      loop {
        n += 1
        yield
      }
    }
  }
  loop {
    m += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_race_in_a_suspend_body_agrees() {
    must_agree("rv128-susp", SUSPENDED, &ticks(16));
}

/// A race in an actor's `on` handler after its first wait, the handler
/// raised again while the race runs.
const HANDLER: &str = r#"game Handler { target: dmg, edition: 1 }
var hits: u8 = 0
var k: u8 = 0
var won: u8 = 0
actor A 8x8 {
  on ping {
    yield
    race {
      wait 4
      won += 1
    } with {
      loop {
        k += 1
        yield
      }
    }
    hits += 1
  }
}
scene S {
  spawn A()
  loop {
    wait 3
    emit ping
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_race_in_a_handler_agrees() {
    must_agree("rv128-handler", HANDLER, &ticks(30));
}

/// Top-level `let`s folded as immediates: a negative `i8` added to an
/// `i16` and an `i8`, a `u16` let of two bytes added so it carries, an `fx` and a `px`.
const LETS: &str = r#"game Lets { target: dmg, edition: 1 }
let NEG: i16 = -3
let N8: i8 = -3
let BIG: u16 = 300
let HALF: fx = -0.25
let STEP: px = 3
var w: i16 = 0
var u: u16 = 100
var f: fx = 10
var p: px = 0
var c: u8 = 0
var s: i8 = 0
scene S {
  loop {
    w = w + NEG
    u = u + BIG
    f += HALF
    p += STEP
    s = s + N8
    if w < NEG { c += 1 }
    if s < N8 { c += 1 }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_top_level_lets_of_several_types_agree() {
    must_agree("rv128-lets", LETS, &ticks(12));
}

/// Lets whose literal is narrower than their type: a `u16` of 5 added
/// across a carry, an `i16` of -1, and a let folded from other lets.
const NARROW_LETS: &str = r#"game NarrowLets { target: dmg, edition: 1 }
let SMALL: u16 = 5
let SN: i16 = -1
let SUM: u8 = 2 + 3
let TWICE: u8 = SUM * 2
var v: u16 = 250
var w: i16 = 1
var t: u8 = 0
scene S {
  loop {
    v = v + SMALL
    w = w + SN
    t = t + TWICE
    yield
  }
}
start S
"#;

#[test]
fn rv128_narrow_literal_lets_agree() {
    must_agree("rv128-narrow-lets", NARROW_LETS, &ticks(8));
}

/// An actor's race inside its own `suspend others` body: the kind walk's
/// freeze test after the parent trail must still reach the branch records.
const KIND_SUSPENDED: &str = r#"game KindSusp { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var other: u8 = 0
actor A 8x8 {
  wait 2
  suspend others {
    race {
      wait 6
    } with {
      loop {
        n += 1
        yield
      }
    }
  }
  loop {
    m += 1
    yield
  }
}
scene S {
  spawn A()
  loop {
    other += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_an_actors_race_in_its_suspend_body_agrees() {
    must_agree("rv128-kind-susp", KIND_SUSPENDED, &ticks(16));
}

/// A pooled actor killed by its handler while its race's later branch
/// waits, and the slot spawned again: the new actor's branch record starts
/// null.
const KILLED: &str = r#"game Killed { target: dmg, edition: 1 }
var spins: u8 = 0
var made: u8 = 0
actor B 8x8 {
  race {
    wait 50
  } with {
    loop {
      spins += 1
      yield
    }
  }
  on zap { kill }
}
pool bs: B[1]
scene S {
  loop {
    spawn B() in bs else { }
    made += 1
    wait 4
    emit zap
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_slot_reused_after_a_kill_mid_race_agrees() {
    must_agree("rv128-killed", KILLED, &ticks(24));
}

/// Text on the background in a scene with a map and no HUD, written over
/// the map's cells, then a `settile` on one of them and more text.
const TEXT_MAP: &str = r#"game TextMap { target: dmg, edition: 1 }
tiles t (empty, wall)
map level cell 8 ram legend { '.': empty, '#': wall } """
#####
#...#
#####
"""
var k: u8 = 0
scene Level {
  map level
  text "AB" at (1, 1)
  wait 2
  settile(level, 1, 1, t.wall)
  k += 1
  text "C{k}" at (0, 0)
  wait 2
  loop { yield }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_text_over_a_map_without_a_hud_agrees() {
    must_agree("rv128-text-map", TEXT_MAP, &ticks(8));
}

/// Operands deeper tree first: the right side is deeper, so it is
/// computed first and its temporary held while the left side calls a `fn`
/// whose own body computes in temporaries.
const CALL_LEFT: &str = r#"game CallLeft { target: dmg, edition: 1 }
var a: u8 = 3
var b: u8 = 1
var c: u8 = 2
var x: u8 = 0
var y: u8 = 0
fn f(n: u8) -> u8 { return ((n + 1) + (n + 2)) + n }
scene S {
  loop {
    x = f(a) + ((b + c) + (c + 1))
    if f(b) < (a + c) + (b + 1) { y += 1 }
    a +%= 1
    if a > 9 { a = 0 }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_call_on_the_shallower_side_agrees() {
    must_agree("rv128-call-left", CALL_LEFT, &ticks(12));
}

/// A later branch that kills its actor, with a trail of the actor after
/// the main trail in the walk: nothing of the actor runs after the kill.
const KILL_BRANCH: &str = r#"game KillBranch { target: dmg, edition: 1 }
var after: u8 = 0
var made: u8 = 0
actor B 8x8 {
  race {
    wait 50
  } with {
    wait 3
    kill
  }
  every frame { after += 1 }
}
pool bs: B[1]
scene S {
  loop {
    spawn B() in bs else { }
    made += 1
    wait 5
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv128_a_kill_in_a_later_branch_stops_the_actors_later_trails() {
    must_agree("rv128-kill-branch", KILL_BRANCH, &ticks(24));
}
