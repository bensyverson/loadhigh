//! Leaf MEpsbB: a waiting `when` or `every N` handler with `race` or `par`
//! branches tracks its trigger once a turn, when its turn is over (04 ▸ 3).
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::busy_handlers::{HEAD, all_agree, presses};
use crate::rv114_probes::ticks;

/// `when` and waiting `every N` handlers with branches, the two the warm
/// test runs first.
fn tracked_cases() -> Vec<(&'static str, String, String)> {
    let scene = |head: &str, body: &str| {
        format!(
            "{HEAD}var x: bool = false
scene S {{
  {head} {{
{body}
  }}
  loop {{
    i += 1
    if i % 5 == 1 {{ x = true }}
    if i % 5 == 4 {{ x = false }}
    yield
  }}
}}
start S
"
        )
    };
    let pooled = |head: &str, body: &str| {
        format!(
            "{HEAD}actor T 8x8 {{
  x: bool = false
  k: u8 = 0
  {head} {{
{body}
  }}
  loop {{
    k +%= 1
    if k % 5 == 1 {{ x = true }}
    if k % 5 == 4 {{ x = false }}
    yield
  }}
}}
pool ts: T[2]
scene S {{
  spawn T(pos: (0, 0)) in ts
  yield
  yield
  spawn T(pos: (8, 0)) in ts
}}
start S
"
        )
    };
    // A later branch wins while the handler is busy.
    let wins = "race {\n wait 9\n n +%= 1\n } with {\n wait 2\n n +%= 100\n }";
    // A later branch wins in the turn the handler is entered.
    let at_once = "race {\n wait 5\n } with {\n n +%= 1\n }";
    // The last branch of a `par` ends it.
    let par_last = "par {\n wait 1\n } with {\n wait 4\n }\n n +%= 1";
    // A later branch changes the condition after the handler's turn began.
    let clears = "n +%= 1\n par {\n wait 6\n } with {\n yield\n x = false\n }";
    // And a nested one.
    let nested = "n +%= 1
race {
  wait 9
} with {
  race {
    wait 8
  } with {
    yield
    x = false
  }
  yield
  x = true
  yield
}";
    // The condition holds again before the next turn, so the value kept
    // at the entry's turn shows: no turn after the entry's tracks.
    let restored = format!(
        "{HEAD}var x: bool = true
scene S {{
  when x {{
    race {{
      wait 5
    }} with {{
      x = false
    }}
    n +%= 1
  }}
  loop {{
    x = true
    yield
  }}
}}
start S
"
    );
    vec![
        ("when-restored", restored, ticks(12)),
        ("every-wins", scene("every 3", wins), ticks(40)),
        ("every-at-once", scene("every 3", at_once), ticks(40)),
        ("every-par", scene("every 2", par_last), ticks(40)),
        ("every-guarded", scene("every 3 when x", wins), ticks(40)),
        ("when-wins", scene("when x", wins), ticks(40)),
        ("when-at-once", scene("when x", at_once), ticks(40)),
        ("when-clears", scene("when x", clears), ticks(40)),
        ("when-nested", scene("when x", nested), ticks(40)),
        ("pooled-every-wins", pooled("every 3", wins), ticks(40)),
        (
            "pooled-every-at-once",
            pooled("every 3", at_once),
            ticks(40),
        ),
        ("pooled-when-clears", pooled("when x", clears), ticks(40)),
        ("pooled-when-nested", pooled("when x", nested), ticks(40)),
    ]
}

/// An `every N` whose body waits counts its phase once a turn: when a
/// later branch ends the statement the walk goes back to the handler's
/// turn, which must not count again. A waiting `when` handler keeps its
/// condition's value as its turn ends, after every branch has run.
#[test]
fn a_tracked_handler_tracks_once_after_all_its_branches() {
    all_agree("busy-tracked", &tracked_cases()[..2]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tracked_handlers_through_their_branches() {
    all_agree("busy-tracked", &tracked_cases()[2..]);
}

/// The walk's second pass: a tracked handler frozen between its turns, and
/// one whose own branches suspend, so the walk goes from the first pass to
/// the second between its turn and its last branch's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tracked_handlers_under_suspensions() {
    let scene = |head: &str, body: &str, main: &str| {
        format!(
            "{HEAD}var x: bool = false
actor T 8x8 {{
  loop {{
    m +%= 1
    yield
  }}
}}
scene S {{
  {head} {{
{body}
  }}
  spawn T(pos: (0, 0))
  loop {{
    i += 1
    if i % 5 == 1 {{ x = true }}
    if i % 5 == 4 {{ x = false }}
{main}
    yield
  }}
}}
start S
"
        )
    };
    let wins = "race {\n wait 9\n n +%= 1\n } with {\n wait 2\n n +%= 100\n }";
    // Another trail's suspension freezes the handler while it is busy.
    let frozen = "if i % 6 == 3 { suspend others { wait 4 } }";
    // Frozen while busy, with the phase to show for it.
    let long = "n +%= 1\n race {\n wait 11\n } with {\n wait 10\n }";
    let shortly = "if i % 7 == 3 { suspend others { wait 2 } }";
    // The handler's own: its first branch's, and a later one's.
    let first = "race {
  suspend others {
    wait 3
  }
  n +%= 1
} with {
  wait 9
}";
    let later = "race {
  wait 9
} with {
  wait 1
  suspend others {
    wait 3
  }
  n +%= 100
}";
    let kills = "race {\n wait 9\n } with {\n wait 2\n n +%= 1\n kill self\n }";
    // A pooled kind's handler, its slot the issuer.
    let pooled = |head: &str, body: &str| {
        format!(
            "{HEAD}actor T 8x8 {{
  x: bool = false
  k: u8 = 0
  {head} {{
{body}
  }}
  loop {{
    k +%= 1
    if k % 5 == 1 {{ x = true }}
    if k % 5 == 4 {{ x = false }}
    yield
  }}
}}
pool ts: T[2]
scene S {{
  spawn T(pos: (0, 0)) in ts
  yield
  yield
  spawn T(pos: (8, 0)) in ts
  loop {{
    i += 1
    yield
  }}
}}
start S
"
        )
    };
    all_agree(
        "busy-suspended",
        &[
            ("every-frozen", scene("every 3", wins, frozen), ticks(40)),
            ("when-frozen", scene("when x", wins, frozen), ticks(40)),
            (
                "every-frozen-busy",
                scene("every 4", long, shortly),
                ticks(90),
            ),
            ("every-first", scene("every 3", first, ""), ticks(40)),
            ("when-first", scene("when x", first, ""), ticks(40)),
            ("every-later", scene("every 3", later, ""), ticks(40)),
            ("when-later", scene("when x", later, ""), ticks(40)),
            ("pooled-every-later", pooled("every 3", later), ticks(40)),
            ("pooled-when-later", pooled("when x", later), ticks(40)),
            // The slot killed in the last branch's turn tracks nothing.
            ("pooled-every-kill", pooled("every 3", kills), ticks(40)),
            ("pooled-when-kill", pooled("when x", kills), ticks(40)),
        ],
    );
}

/// A handler whose `par` or `race` is its first statement: the first
/// branch waits or not in the entry's own turn.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_handler_that_forks_at_once() {
    let scene = |head: &str, body: &str| {
        format!(
            "{HEAD}var x: bool = false
scene S {{
  {head} {{
{body}
  }}
  loop {{
    i += 1
    x = i % 3 != 0
    yield
  }}
}}
start S
"
        )
    };
    // Only a later branch waits.
    let later_waits = "par {
  n +%= 1
} with {
  wait 5
  n +%= 100
}";
    let first_waits = "par {
  wait 1
  n +%= 1
} with {
  wait 5
  n +%= 100
}";
    let heads = [
        ("press", "on press a"),
        ("release", "on release a"),
        ("frame", "every frame"),
        ("every", "every 2"),
        ("when", "when x"),
    ];
    let mut cases = Vec::new();
    for (name, head) in heads {
        for (shape, body) in [("later", later_waits), ("first", first_waits)] {
            let input = if head.starts_with("on ") {
                presses(30)
            } else {
                ticks(30)
            };
            cases.push((format!("{name}-{shape}"), scene(head, body), input));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s, i)| (n.as_str(), s.clone(), i.clone()))
        .collect();
    all_agree("busy-at-once", &cases);
}
