//! Leaf nKrsTG: `race` (patterns.md T12, T13 and §8; 06 ▸ Trails): each
//! branch after the first runs on its own trail record, R or T by its own
//! waits, after its parent's in the walk; the fork stores each one's
//! resume, the first branch falls in on the parent trail, the winner nulls
//! every other branch's record (a T loser's timer too) and jumps to the
//! join, whose waits store to the parent trail whichever branch won. Built
//! through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// The platformer's death: a looping first branch that yields, a second
/// that waits a count and wins, the whole race again on every pass of the
/// loop around it; and a first branch that wins on a timed wait of its
/// own, so the parent trail is a T record; and a second branch that wins
/// while the first counts a long wait, whose timer the join's `yield`
/// must not inherit.
const DEATH: &str = r#"game Races { target: dmg, edition: 1 }
var deaths: u8 = 0
var fell: u8 = 0
var quick: u8 = 0
actor Hero 8x8 {
  vy: u8 = 0
  loop {
    wait 3
    vy = 0
    race {
      loop {
        vy += 1
        fell += 1
        yield
      }
    } with {
      wait 9
    }
    deaths += 1
    race {
      wait 2
      quick += 1
    } with {
      wait 20
      quick += 100
    }
    race {
      wait 40
      quick += 1
    } with {
      wait 5
    }
    yield
    quick += 10
  }
}
scene S {
  spawn Hero()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_whose_second_branch_wins_agrees_with_the_interpreter() {
    must_agree("race-death", DEATH, &ticks(80));
}

/// Four branches in a scene's script: a `wait until` winner, a race
/// nested in it whose later branch's record the walk must reach before the
/// next branch's (the third branch reads what it writes in the same tick),
/// and a join that waits on the parent trail after a later branch won;
/// then a first branch that wins while a race nested in the second still
/// runs, whose records the win nulls too.
const NESTED: &str = r#"game Races { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var joins: u8 = 0
var next: u8 = 7
scene S {
  loop {
    race {
      loop {
        n += 1
        yield
      }
    } with {
      race {
        wait 4
        b += 1
      } with {
        loop {
          c += 1
          yield
        }
      }
      wait until n >= next
      next += 7
      a += 1
    } with {
      loop {
        d = c
        yield
      }
    } with {
      wait 30
    }
    joins += 1
    wait 2
    n += 1
    race {
      wait 3
    } with {
      race {
        wait 50
      } with {
        loop {
          b += 1
          yield
        }
      }
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_races_of_four_branches_agree_with_the_interpreter() {
    must_agree("race-nested", NESTED, &ticks(90));
}

/// A race in a pooled actor that kills its own slot from a later branch,
/// so a slot reused by the next spawn starts with its branch records null;
/// and the scene's `suspend others`, which freezes a branch's timer as it
/// does the parent's.
const POOLED: &str = r#"game Races { target: dmg, edition: 1 }
var made: u8 = 0
var ran: u8 = 0
var frozen: u8 = 0
actor Blip 8x8 {
  t: u8 = 0
  race {
    loop {
      t += 1
      ran += 1
      yield
    }
  } with {
    wait 6
    kill
  }
}
pool blips: Blip[2]
scene S {
  loop {
    spawn Blip() in blips else { }
    made += 1
    wait 4
    if made == 5 {
      suspend others {
        wait 5
        frozen += 1
      }
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_in_a_pooled_actor_that_kills_itself_agrees_with_the_interpreter() {
    must_agree("race-pooled", POOLED, &ticks(70));
}

/// A `goto` in the first branch stops the trail there, so the later
/// branches do not run in that tick (ldh-interp race.rs ▸ race_turn: a
/// stop ends the race), though their records come later in the walk; the
/// same from inside a nested race.
const GOTO: &str = r#"game Races { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var trips: u8 = 0
scene S {
  trips += 1
  race {
    wait 3
    race {
      wait 2
      goto T
    } with {
      loop {
        m += 1
        yield
      }
    }
  } with {
    loop {
      n += 1
      yield
    }
  }
}
scene T {
  wait 2
  if trips < 3 { goto S }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_in_a_branch_stops_the_later_branches_agrees_with_the_interpreter() {
    must_agree("race-goto", GOTO, &ticks(30));
}

/// A branch waiting on a button: the second branch's `wait press` on an R
/// record of its own, and the first's `wait release`.
const PRESS: &str = r#"game Races { target: dmg, edition: 1 }
var won_a: u8 = 0
var won_b: u8 = 0
scene S {
  loop {
    race {
      wait release b
      won_b += 1
    } with {
      wait press a
      won_a += 1
    }
    yield
  }
}
start S
"#;

/// A join reached after a later branch won, which suspends the others at
/// once: the interpreter runs the join in the parent's turn, so the actor
/// after the scene's trails is frozen in that same tick; and the suspend
/// body's end after another later winner, so the actor runs again in the
/// tick the body ends.
const JOIN_SUSPENDS: &str = r#"game Races { target: dmg, edition: 1 }
var x: u8 = 0
var other: u8 = 0
var won: u8 = 0
actor A 8x8 {
  loop {
    other += 1
    yield
  }
}
scene S {
  spawn A()
  loop {
    race {
      wait 9
    } with {
      wait 2
    }
    suspend others {
      race {
        wait 9
      } with {
        wait 3
        won += 1
      }
    }
    x += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_join_after_a_later_winner_that_suspends_agrees_with_the_interpreter() {
    must_agree("race-join-suspends", JOIN_SUSPENDS, &ticks(24));
}

/// Wins that return the walk to the parent's turn twice in one tick: an
/// inner race's later branch wins on the outer race's later branch's
/// record, whose join then wins the outer race on the main trail's, whose
/// join loops back into both races.
const CHAIN: &str = r#"game Races { target: dmg, edition: 1 }
var i: u8 = 0
var o: u8 = 0
var j: u8 = 0
scene S {
  loop {
    race {
      wait 40
    } with {
      race {
        wait 9
      } with {
        wait 2
        i += 1
      }
      o += 1
    }
    j += 1
  }
}
start S
"#;

#[test]
fn a_chain_of_later_winners_in_one_tick_agrees_with_the_interpreter() {
    must_agree("race-chain", CHAIN, &ticks(16));
}

/// Later winners in actors: in an `on` handler the scene raises again
/// while the race runs, whose join emits to the scene; in a pooled actor
/// whose join kills it before its later trail; and in a pooled actor's
/// `suspend others` body, where the walk goes back to the parent in the
/// kind's second walk and the owner test keeps the other slot frozen.
const ACTORS: &str = r#"game Races { target: dmg, edition: 1 }
var won: u8 = 0
var hits: u8 = 0
var heard: u8 = 0
var after: u8 = 0
var spun: u8 = 0
actor H 8x8 {
  on ping {
    yield
    race {
      wait 9
    } with {
      wait 2
      won += 1
    }
    hits += 1
    emit pong
  }
}
actor K 8x8 {
  race {
    wait 9
  } with {
    wait 3
  }
  kill
  every frame { after += 1 }
}
actor F 8x8 {
  n: u8 = 0
  wait 12
  suspend others {
    while n < 3 {
      race {
        wait 9
      } with {
        wait 2
        spun += 1
        n += 1
      }
    }
  }
  loop { yield }
}
pool ks: K[1]
pool fs: F[2]
scene S {
  spawn H()
  spawn F() in fs else { }
  spawn F() in fs else { }
  on pong { heard += 1 }
  loop {
    spawn K() in ks else { }
    emit ping
    wait 3
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_later_winners_in_actors_agree_with_the_interpreter() {
    must_agree("race-actors", ACTORS, &ticks(40));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_branches_waiting_on_buttons_agree_with_the_interpreter() {
    let input = r#"{"ticks": 40, "keys": [[3, ["a"]], [5, []], [9, ["b"]], [12, []], [15, ["a", "b"]], [18, []], [24, ["a"]], [26, []]], "pokes": []}"#;
    must_agree("race-press", PRESS, input);
}

/// Later branches that never wait (review rv129 F2): each still runs on a
/// record of its own, first at that record's turn in the fork's tick, so
/// in an actor's main trail the second of three wins there and the third
/// never runs; in a handler, the join runs at the handler's turn; one
/// whose branch nests a race of its own wins with it; and one that leaves
/// by `goto` while the first counts a wait.
const NEVER_WAITS: &str = r#"game NeverWaits { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var e: u8 = 0
var h: u8 = 0
var n: u8 = 0
var trips: u8 = 0
actor A 8x8 {
  loop {
    race {
      wait 3
      a += 1
    } with {
      b += 1
    } with {
      c += 1
    }
    d += 1
    yield
  }
  on press a {
    race {
      wait 4
    } with {
      h += 1
    }
    e += 1
  }
}
scene S {
  trips += 1
  spawn A()
  wait 2
  race {
    loop {
      n += 1
      yield
    }
  } with {
    race {
      wait 6
    } with {
      n += 10
    }
    n += 100
  }
  wait 12
  race {
    wait 30
  } with {
    goto T
  }
  n += 50
}
scene T {
  wait 3
  if trips < 2 { goto S }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_later_branches_that_never_wait_agree_with_the_interpreter() {
    let input =
        r#"{"ticks": 60, "keys": [[4, ["a"]], [5, []], [9, ["a"]], [10, []]], "pokes": []}"#;
    must_agree("race-never-waits", NEVER_WAITS, input);
}
