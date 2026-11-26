//! Leaf V2ggwo: a `race`'s `finally` at every exit (04 ▸ 4; ldh-interp
//! race.rs), `break`, `continue` and `return` out of a race, and `par`.
//! A race with a `finally` keeps a hidden byte in its owner's storage, set
//! at the fork and cleared as the `finally` runs: at the join, after the
//! losers' nested ones; at a `break`, `continue`, `return`, `goto` or own
//! `kill` inside it, innermost first; and in phase 5, for the trails a
//! kill or a scene change aborts (each trail's abort entry, patterns.md
//! Errata 179). Built through gbcli and compared with the interpreter
//! tick by tick.

use crate::rv114_probes::must_agree;

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// The finally after a first branch's win, after a later branch's win,
/// and after a loser whose own nested race's finally reads a local the
/// loser bound before its wait.
const WINS: &str = r#"game RaceWins { target: dmg, edition: 1 }
var f: u8 = 0
var g: u8 = 0
var h: u16 = 0
var won: u8 = 0
var t: u8 = 0
scene S {
  every frame { t += 1 }
  on press a {
    race {
      wait 3
      won = 1
    } with {
      wait press b
      won = 2
    } finally {
      f += 1
    }
  }
  loop {
    race {
      wait 5
      won += 10
    } with {
      let k = t
      race {
        wait 40
      } with {
        wait 50
      } finally {
        h += k as u16 + 100
      }
    } finally {
      g += 1
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_finally_runs_after_every_win() {
    must_agree(
        "fin-wins",
        WINS,
        &keys(
            40,
            r#"[2, ["a"]], [3, []], [12, ["a"]], [13, []], [14, ["b"]], [15, []]"#,
        ),
    );
}

/// A `goto` in a branch runs that race's `finally` (and an enclosing
/// one's, innermost first) at the statement; the scene change aborts the
/// other trails' races in phase 5, the scene's first, then each live
/// slot's.
const GOTO: &str = r#"game RaceGoto { target: dmg, edition: 1 }
var f: u16 = 0
var order: u16 = 0
actor K 8x8 {
  id: u8 = 0
  loop {
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f += 10
      order = order * 4 + id as u16
    }
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  on press a {
    race {
      wait 90
    } with {
      race {
        wait press b
        goto T
      } with {
        wait 70
      } finally {
        f += 100
        order = order * 4 + 3
      }
    } finally {
      f += 1000
      order = order * 4
    }
  }
  race {
    loop { yield }
  } with {
    wait 99
  } finally {
    f += 1
    order = order * 4 + 1
  }
}
scene T {
  loop { yield }
}
start S
"#;

#[test]
fn a_goto_runs_its_own_and_the_old_scenes_finallys() {
    must_agree(
        "fin-goto",
        GOTO,
        &keys(12, r#"[2, ["a"]], [3, []], [5, ["b"]], [6, []]"#),
    );
}

/// A handler's `kill` aborts the slot's main script in phase 5, its
/// `finally` reading the slot's fields; a branch's own `kill` runs its
/// race's `finally` at the statement, and phase 5 does not run it again.
const KILL: &str = r#"game RaceKill { target: dmg, edition: 1 }
var f: u16 = 0
actor K 8x8 {
  id: u8 = 0
  on press a { if id == 1 { kill } }
  race {
    wait 50
  } with {
    wait press b
    kill
  } finally {
    f += id as u16
    f = f * 3
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_runs_the_finally_at_the_statement_or_in_phase_5() {
    must_agree(
        "fin-kill",
        KILL,
        &keys(12, r#"[2, ["a"]], [3, []], [6, ["b"]], [7, []]"#),
    );
}

/// `break` and `continue` out of a race inside a loop, from the first
/// branch and from a later one, each running the `finally` first; a
/// `return` out of a race in a handler ends the handler after it.
const EXITS: &str = r#"game RaceExits { target: dmg, edition: 1 }
var f: u16 = 0
var n: u8 = 0
var after: u8 = 0
var r: u8 = 0
scene S {
  on press b {
    race {
      wait press a
      return
    } with {
      wait 200
    } finally {
      r += 1
    }
    r += 50
  }
  loop {
    n += 1
    race {
      wait 2
      if n == 3 { break }
      if n == 1 { continue }
    } with {
      wait 1
      yield
      if n == 2 { continue }
      if n == 5 { break }
    } finally {
      f = f * 2 + 1
    }
    after += 1
    if n > 8 { break }
  }
  after += 100
  loop {
    n += 1
    race {
      wait 3
    } with {
      yield
      if n > 6 { break }
    } finally {
      f += 1000
    }
  }
  after += 50
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_break_continue_and_return_out_of_a_race_run_the_finally() {
    must_agree(
        "fin-exits",
        EXITS,
        &keys(40, r#"[3, ["b"]], [4, []], [7, ["a"]], [8, []]"#),
    );
}

/// `par`: the statement ends with its last branch, whichever it is, then
/// its `finally` runs; a `break` out of a `par` branch aborts the others.
const PAR: &str = r#"game Pars { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var f: u8 = 0
var n: u8 = 0
scene S {
  on press a {
    par {
      wait 2
      a += 1
    } with {
      wait press b
      b += 1
    } finally {
      f += 1
    }
  }
  loop {
    n += 1
    par {
      wait 4
      a += 10
    } with {
      wait 2
      b += 10
      if n == 3 { break }
    } finally {
      f += 10
    }
  }
  loop { yield }
}
start S
"#;

/// `when c` handlers (04 ▸ 3): one fires on each rising edge of its
/// condition, and at its owner's first turn if the condition holds; one
/// whose body waits tracks the edge while it waits, so a rise then is
/// dropped; a pooled actor's, each slot's edge its own, its condition
/// reading the slot's field.
const WHEN: &str = r#"game Whens { target: dmg, edition: 1 }
var x: u8 = 1
var n: u8 = 0
var m: u8 = 0
var hits: u16 = 0
var t: u8 = 0
actor K 8x8 {
  id: u8 = 0
  when t % 4 == id {
    hits = hits * 2 + id as u16
    if hits > 5000 { hits = 0 }
  }
  loop { yield }
}
pool ks: K[2]
scene S {
  on press a { x = 0 }
  on press b { x = 1 }
  every frame { t += 1 }
  when x == 1 { n += 1 }
  when x == 1 {
    m += 1
    wait 6
  }
  spawn K(id: 1) in ks
  spawn K(id: 3) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_when_handlers_fire_on_rising_edges() {
    must_agree(
        "when-edges",
        WHEN,
        &keys(
            30,
            r#"[2, ["a"]], [3, []], [4, ["b"]], [5, []], [6, ["a"]], [7, []], [8, ["b"]], [9, []], [14, ["a"]], [15, []], [17, ["b"]], [18, []]"#,
        ),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_par_ends_with_its_last_branch() {
    must_agree(
        "fin-par",
        PAR,
        &keys(30, r#"[2, ["a"]], [3, []], [9, ["b"]], [10, []]"#),
    );
}
