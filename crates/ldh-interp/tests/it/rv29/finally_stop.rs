//! Probes of the `finally` stop (race.rs ▸ Aborted; 04 ▸ 4, `finally`,
//! Revision 78): a `finally` that stops its trail wins over the exit it
//! runs for, every enclosing `finally` still runs once, innermost first,
//! and nothing after the statement runs. `ord` records the order: each
//! `finally` appends its digit, and a 9 marks code that must not run.

use ldh_ir::Button::A;

use super::{HEAD, records, var};

/// `die` kills its caller's actor through a proc; `zap` kills another.
const PRELUDE: &str = "var after: u8 = 0
var n: u8 = 0
var ord: u32 = 0
var v: u8 = 0
proc die() {
  kill
}
proc zap(t: F) {
  kill t
}
actor F 8x8 {
  loop { yield }
}
";

/// `PRELUDE`, then actor `E` with `body` as its main script, spawned by
/// scene `S`, which also spawns an `F` and keeps it in `f`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}actor E 8x8 {{
  var f: F? = none
{body}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    )
}

/// Three races nested, each in a loop in the branch of the one around it.
/// The innermost is left by `break` and its `finally` ends normally; the
/// middle one is then left by `break` and its `finally` kills; the outer
/// one's `finally` runs once, last. Nothing after any loop runs.
#[test]
fn a_stop_in_the_middle_of_three_nested_finally_bodies() {
    let body = "  loop {
    race {
      loop {
        race {
          loop {
            race {
              wait 1
              break
            } with {
              wait 9
            } finally {
              ord = ord * 10 + 3
            }
          }
          break
        } with {
          wait 9
        } finally {
          ord = ord * 10 + 2
          die()
          ord = ord * 10 + 9
        }
      }
      ord = ord * 10 + 9
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 1
    }
    ord = ord * 10 + 9
  }
  after = 1
  loop { yield }";
    let r = records(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 321, 321]);
    assert_eq!(var(&r, "after"), [0; 4]);
    assert!(r[3].actors.is_empty(), "{:?}", r[3].actors);
}

/// The loser's inner `finally` and the race's own both kill: each runs
/// once, the loser's first, and the trail stops.
#[test]
fn a_stop_in_both_the_losers_finally_and_the_races_own() {
    let body = "  loop {
    race {
      wait 1
      break
    } with {
      race {
        wait 9
      } with {
        wait 9
      } finally {
        ord = ord * 10 + 1
        die()
      }
    } finally {
      ord = ord * 10 + 2
      die()
      ord = ord * 10 + 9
    }
  }
  after = 1
  loop { yield }";
    let r = records(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 12, 12]);
    assert_eq!(var(&r, "after"), [0; 4]);
}

/// A `par` whose second branch's inner `finally` kills as the first
/// branch's `break` aborts it, while a third branch's `finally` ends
/// normally: every `finally` runs once and the trail stops.
#[test]
fn a_par_with_one_stopping_and_one_normal_losers_finally() {
    let body = "  loop {
    par {
      wait 1
      break
    } with {
      race {
        wait 9
      } with {
        wait 9
      } finally {
        ord = ord * 10 + 1
        die()
      }
    } with {
      race {
        wait 9
      } with {
        wait 9
      } finally {
        ord = ord * 10 + 2
      }
    } finally {
      ord = ord * 10 + 3
    }
  }
  after = 1
  loop { yield }";
    let r = records(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 123, 123]);
    assert_eq!(var(&r, "after"), [0; 4]);
}

/// A `finally` whose proc kills other actors does not stop its own trail:
/// the `break` it ran for proceeds, and the trail goes on past the loop.
#[test]
fn a_finally_that_kills_another_actor_lets_the_exit_proceed() {
    let src = format!(
        "{PRELUDE}pool fs: F[2]
actor E 8x8 {{
  loop {{
    race {{
      wait 1
      break
    }} with {{
      wait 9
    }} finally {{
      ord = ord * 10 + 1
      for k in fs {{
        zap(k)
      }}
      ord = ord * 10 + 2
    }}
  }}
  after = 1
  loop {{ yield }}
}}
scene S {{
  spawn F in fs
  spawn E
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 12, 12]);
    assert_eq!(var(&r, "after"), [0, 0, 1, 1]);
    assert_eq!(r[3].actors.len(), 1, "{:?}", r[3].actors);
}

/// A stop while the trail holds `suspend others`: the suspension is not
/// released at the stop but ends in phase 5 with the slot, once. G, frozen
/// meanwhile, counts again from the next tick.
#[test]
fn a_finally_stop_inside_suspend_others_releases_in_phase_5() {
    let src = format!(
        "{PRELUDE}var s: u8 = 0
actor E 8x8 {{
  wait 1
  suspend others {{
    loop {{
      race {{
        wait 2
        break
      }} with {{
        wait 9
      }} finally {{
        ord = ord * 10 + 1
        die()
      }}
    }}
    after = 1
  }}
  loop {{ yield }}
}}
actor G 8x8 {{
  loop {{
    s += 1
    yield
  }}
}}
scene S {{
  spawn E
  spawn G
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 7, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 0, 0, 1, 1, 1]);
    assert_eq!(var(&r, "after"), [0; 7]);
    // G, walked after E, is frozen from tick 2, when E issues, through tick
    // 4, when E stops: a release at the stop would let G run in tick 4.
    assert_eq!(var(&r, "s"), [0, 1, 1, 1, 1, 2, 3]);
}

/// A handler's race left by `return`... a handler has no `return`; its
/// race left by `break` whose loser's `finally` kills through an `emit`
/// is rv28_fixes' case. Here: a proc's race left by `return` with a value,
/// called as the whole right-hand side inside the caller's own race's
/// `finally`, kills: the caller's `finally` stops there, and the
/// caller's race (left by `break`) does not go on to its loop's end.
#[test]
fn a_procs_return_whose_finally_kills_inside_the_callers_finally() {
    let src = format!(
        "{PRELUDE}proc ret() -> u8 {{
  race {{
    return 3
  }} with {{
    n = 7
  }} finally {{
    ord = ord * 10 + 1
    die()
    ord = ord * 10 + 9
  }}
  return 4
}}
actor E 8x8 {{
  on press a {{
    loop {{
      race {{
        wait 1
        break
      }} with {{
        wait 9
      }} finally {{
        ord = ord * 10 + 2
        v = ret()
        ord = ord * 10 + 9
      }}
    }}
    after = 1
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 4, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "ord"), [0, 0, 21, 21]);
    assert_eq!(var(&r, "v"), [0; 4]);
    assert_eq!(var(&r, "after"), [0; 4]);
}

/// rv29 F7: `ldh check` accepted a `break` in a `finally` body that leaves
/// it for the loop around the race. 04 ▸ 4 calls a `finally` body a proc
/// body ("must not wait (checked: it's a proc body)"), and a proc body has
/// no loop outside it to leave: D-BREAK-OUTSIDE-LOOP (leaf Y9BjfP).
#[test]
fn a_break_that_leaves_a_finally_is_refused() {
    let src = format!(
        "{HEAD}var m: u8 = 0
scene S {{
  loop {{
    m += 1
    race {{
      wait 1
      continue
    }} with {{
      wait 9
    }} finally {{
      break
    }}
  }}
  loop {{ yield }}
}}
start S
"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let errors: Vec<&str> = ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(errors, ["D-BREAK-OUTSIDE-LOOP"]);
}

/// Unchecked, F7's two meanings, pinned as built: the program is refused,
/// and handed it anyway the interpreter runs it without a panic, each loop
/// turn waiting. The normal end's `finally` breaks the loop at once; the
/// `continue` exit's drops the `break` (race.rs ▸ run_finally reads only a
/// stop), so `m` counts on.
#[test]
fn an_unchecked_break_in_a_finally_runs_bounded() {
    let run = |body: &str| {
        let files = crate::support::parse_clean("t.ldh", &format!("{HEAD}{body}"));
        crate::support::run_refused(
            &files,
            &crate::support::input(5, &[]),
            "D-BREAK-OUTSIDE-LOOP",
        )
        .unwrap_or_else(|e| panic!("{e:?}"))
    };
    let normal = run("var n: u8 = 0
var after: u8 = 0
scene S {
  loop {
    n += 1
    race {
      wait 1
    } with {
      wait 9
    } finally {
      break
    }
  }
  after = 1
  loop { yield }
}
start S
");
    assert_eq!(var(&normal, "n"), [1, 1, 1, 1, 1]);
    assert_eq!(var(&normal, "after"), [0, 1, 1, 1, 1]);
    let exit = run("var m: u8 = 0
var after2: u8 = 0
scene S {
  loop {
    m += 1
    race {
      wait 1
      continue
    } with {
      wait 9
    } finally {
      break
    }
  }
  after2 = 1
  loop { yield }
}
start S
");
    assert_eq!(var(&exit, "m"), [1, 2, 3, 4, 5]);
    assert_eq!(var(&exit, "after2"), [0; 5]);
}
