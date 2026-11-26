//! Review rv129's probes of commits 836250ee (scenes code runs in: a
//! `ram` map's reach, a kind's layer-less text) and 4ba89864 (a later
//! race winner rejoins at the parent's turn; a suspending trail's freeze
//! test reaches its branch records): small programs built through gbcli
//! and compared with the interpreter tick by tick. A red probe is a
//! finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// An actor spawned from a parameterless `proc` (inlined, ldh-lower
/// frames.rs ▸ inlined) in a second scene: statics.rs ▸ groups does not
/// look into a call, so the kind's group lists only the first scene, and
/// the second scene's walk does not visit it.
const INLINED_SPAWN: &str = r#"game InlSpawn { target: dmg, edition: 1 }
var n: u8 = 0
actor Counter 8x8 {
  loop {
    n += 1
    yield
  }
}
proc make() {
  spawn Counter()
}
scene Level {
  spawn Counter()
  wait 3
  goto Away
}
scene Away {
  make()
  loop { yield }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_an_actor_spawned_from_an_inlined_proc_in_another_scene_agrees() {
    must_agree("rv129-inlined-spawn", INLINED_SPAWN, &ticks(12));
}

/// The same with a `ram` map read: ram_map_reach takes the kind's scenes
/// from its groups, so `Peek`'s read of `lv` from `Away` (which does not
/// show it) is not refused.
const INLINED_PEEK: &str = r#"game InlPeek { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } """
##
##
"""
var seen: bool = false
var n: u8 = 0
actor Peek 8x8 {
  loop {
    seen = props_at(lv, 0, 0).solid
    n += 1
    yield
  }
}
proc make() {
  spawn Peek()
}
scene Level {
  map lv
  spawn Peek()
  wait 3
  goto Away
}
scene Away {
  make()
  loop { yield }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_ram_map_read_by_an_actor_spawned_from_an_inlined_proc_agrees_or_is_refused() {
    agrees_or_is_refused(
        "rv129-inlined-peek",
        INLINED_PEEK,
        &ticks(12),
        "from code that can run in scene `Away`, which does not show it",
    );
}

/// A later branch with no wait wins in the tick the race forks, in a loop
/// whose join waits: the rejoin returns to the parent in the fork's tick.
const SAME_TICK: &str = r#"game SameTick { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
scene S {
  loop {
    race {
      wait 5
      a += 1
    } with {
      b += 1
    }
    c += 1
    wait 2
  }
}
start S
"#;

/// A later branch that never waits has no record (shape D), and ldh-gb
/// refuses the LIR as malformed ("a race branch with no record"), though
/// the checker and the lowering accept the program.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_later_branch_that_wins_in_the_forks_tick_agrees() {
    must_agree("rv129-same-tick", SAME_TICK, &ticks(16));
}

/// The same with a wait the branch never reaches, so it has a record.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_later_branch_with_a_record_that_wins_in_the_forks_tick_agrees() {
    let src = SAME_TICK.replace(
        "      b += 1\n",
        "      if c > 200 { yield }\n      b += 1\n",
    );
    must_agree("rv129-same-tick-r", &src, &ticks(16));
}

/// A suspend body whose race a later branch wins, ending the body in the
/// same tick: the actors frozen by it (one counting a `wait N`, so its
/// timer is raised and taken back) run again from that tick, as in the
/// interpreter.
const LIFT: &str = r#"game Lift { target: dmg, edition: 1 }
var t: u8 = 0
var e: u8 = 0
var won: u8 = 0
var after: u8 = 0
actor W 8x8 {
  loop {
    wait 3
    t += 1
  }
}
actor E 8x8 {
  loop {
    e += 1
    yield
  }
}
scene S {
  spawn W()
  spawn E()
  wait 4
  suspend others {
    race {
      wait 20
    } with {
      wait 5
      won += 1
    }
  }
  loop {
    after += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_suspend_body_ended_by_a_later_winner_agrees() {
    must_agree("rv129-lift", LIFT, &ticks(24));
}

/// A `goto` in a later branch while the first counts a wait, and a race
/// in the new scene's script whose later branch wins on the first tick.
const LATER_GOTO: &str = r#"game LaterGoto { target: dmg, edition: 1 }
var n: u8 = 0
var trips: u8 = 0
var m: u8 = 0
scene S {
  trips += 1
  race {
    wait 30
    n += 1
  } with {
    wait 2
    goto T
  }
  n += 100
}
scene T {
  race {
    wait 4
  } with {
    if trips > 200 { yield }
    m += 1
  }
  wait 1
  if trips < 3 { goto S }
  loop { yield }
}
start S
"#;

#[test]
fn rv129_a_goto_in_a_later_branch_agrees() {
    must_agree("rv129-later-goto", LATER_GOTO, &ticks(24));
}

/// A race in an actor's second trail (an `on` handler that the main trail
/// does not reach) whose later branch wins; a third trail after it in the
/// walk reads what the join writes in the same tick.
const SECOND_TRAIL: &str = r#"game SecondTrail { target: dmg, edition: 1 }
var j: u8 = 0
var seen: u8 = 0
var k: u8 = 0
actor A 8x8 {
  loop {
    k += 1
    yield
  }
  on press a {
    race {
      wait 9
    } with {
      wait 2
    }
    j += 1
  }
  every frame { seen = j }
}
scene S {
  spawn A()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_race_in_an_actors_second_trail_agrees() {
    let input =
        r#"{"ticks": 24, "keys": [[2, ["a"]], [3, []], [12, ["a"]], [13, []]], "pokes": []}"#;
    must_agree("rv129-second-trail", SECOND_TRAIL, input);
}

/// The handler pressed again while its race runs, its later branch
/// counting: whatever the raise does to a running handler, the branch's
/// record must follow the interpreter.
const REPRESS: &str = r#"game Repress { target: dmg, edition: 1 }
var j: u8 = 0
var k: u8 = 0
var w: u8 = 0
actor A 8x8 {
  on press a {
    race {
      wait 9
      w += 1
    } with {
      loop {
        k += 1
        yield
      }
    }
    j += 1
  }
}
scene S {
  spawn A()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_handler_raced_and_pressed_again_agrees() {
    let input = r#"{"ticks": 30, "keys": [[2, ["a"]], [3, []], [5, ["a"]], [6, []], [20, ["a"]], [21, []]], "pokes": []}"#;
    must_agree("rv129-repress", REPRESS, input);
}

/// The same in a scene's handler, with a later branch that wins.
const SCENE_REPRESS: &str = r#"game SceneRepress { target: dmg, edition: 1 }
var j: u8 = 0
var k: u8 = 0
scene S {
  on press a {
    race {
      wait 9
    } with {
      wait 4
      k += 1
    }
    j += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv129_a_scene_handler_raced_and_pressed_again_agrees() {
    let input = r#"{"ticks": 30, "keys": [[2, ["a"]], [3, []], [4, ["a"]], [5, []], [7, ["a"]], [8, []]], "pokes": []}"#;
    must_agree("rv129-scene-repress", SCENE_REPRESS, input);
}

/// Two levels, each showing its own `ram` map of one tileset, calling one
/// `proc` (and one that passes its parameter on) with their own map: each
/// read is of the running scene's shadow, `Level`'s after its `settile`
/// (question 725 (b); patterns.md Errata 62; ldh-lower's
/// rv129_probes.rs ▸ `rv129_a_proc_called_from_two_levels_with_each_ones_map_lowers`).
const TWO_LEVELS: &str = r#"game TwoLevels { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } """
##
##
"""
map lw cell 8 ram legend { '.': empty, '#': wall } """
.#
..
"""
var seen: bool = false
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
proc peek(m: map, x: i16) {
  seen = props_at(m, x, 0).solid
  if seen { a += 1 } else { b += 1 }
  if tile_at(m, x, 0) == tt.wall { c += 1 }
}
proc look(m: map) {
  peek(m, 0)
}
scene Level {
  map lv
  peek(lv, 1)
  settile(lv, 1, 0, tt.empty)
  peek(lv, 1)
  look(lv)
  wait 3
  goto Away
}
scene Away {
  map lw
  loop {
    peek(lw, 1)
    look(lw)
    yield
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv129_a_proc_called_from_two_levels_with_each_ones_map_agrees() {
    must_agree("rv129-two-levels", TWO_LEVELS, &ticks(9));
}
