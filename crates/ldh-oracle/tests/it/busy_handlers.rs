//! Leaf MEpsbB: a busy handler ignores its trigger until all its trails
//! have ended (04 ▸ 3), `race` and `par` branches included. Built through
//! gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Every case built and compared, so one run names all that diverge.
pub(crate) fn all_agree(prefix: &str, cases: &[(&str, String, String)]) {
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|(name, src, input)| {
            let name = format!("{prefix}-{name}");
            std::panic::catch_unwind(|| must_agree(&name, src, input))
                .is_err()
                .then_some(name)
        })
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

pub(crate) const HEAD: &str = "game P { target: dmg, edition: 1 }
var n: u16 = 0
var m: u16 = 0
var i: u8 = 0
";

/// `a` pressed every other tick.
pub(crate) fn presses(ticks: u32) -> String {
    let keys: Vec<String> = (0..ticks / 2)
        .map(|k| format!(r#"[{}, ["a"]], [{}, []]"#, 2 * k + 1, 2 * k + 2))
        .collect();
    format!(
        r#"{{"ticks": {ticks}, "keys": [{}], "pokes": []}}"#,
        keys.join(", ")
    )
}

/// A scene whose `on E` handler's body is `body`, `E` emitted every tick.
fn on_e(decls: &str, body: &str) -> String {
    format!(
        "{HEAD}event E
{decls}
scene S {{
  on E {{
    yield
{body}
  }}
  loop {{
    i += 1
    emit E
    yield
  }}
}}
start S
"
    )
}

/// Two branches, the first ending before the second.
const PAR: &str = "par {
  wait 1
  n +%= 1
} with {
  wait 4
  n +%= 100
}";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_on_e_is_busy_through_every_shape_of_par() {
    let cases = [
        // The first branch ends in the fork's turn.
        (
            "unwaiting-first",
            on_e("", "par {\n n +%= 1\n } with {\n wait 4\n n +%= 100\n }"),
        ),
        (
            "untimed-first",
            on_e(
                "",
                "par {\n yield\n n +%= 1\n } with {\n yield\n yield\n yield\n n +%= 100\n }",
            ),
        ),
        (
            "race-around-par",
            on_e(
                "",
                "race {
  par {
    wait 1
    n +%= 1
  } with {
    wait 8
    n +%= 2
  }
} with {
  wait 5
  n +%= 50
}",
            ),
        ),
        (
            "par-in-first",
            on_e(
                "",
                "par {
  par {
    wait 1
    n +%= 1
  } with {
    wait 3
    n +%= 2
  }
  n +%= 4
} with {
  wait 6
  n +%= 8
}",
            ),
        ),
        (
            "par-in-later",
            on_e(
                "",
                "par {
  wait 1
  n +%= 1
} with {
  par {
    wait 1
    n +%= 10
  } with {
    wait 4
    n +%= 100
  }
  n +%= 1000
}",
            ),
        ),
        (
            "three-branches",
            on_e(
                "",
                "par {\n wait 1\n } with {\n wait 3\n n +%= 3\n } with {\n wait 5\n n +%= 5\n }",
            ),
        ),
        (
            "finally",
            on_e(
                "",
                "par {\n wait 1\n } with {\n wait 4\n n +%= 1\n } finally {\n m +%= 1\n }",
            ),
        ),
        (
            "again-in-a-loop",
            on_e(
                "",
                "repeat 3 {\n par {\n wait 1\n n +%= 1\n } with {\n wait 3\n n +%= 100\n }\n }",
            ),
        ),
        (
            "task",
            on_e(&format!("task t() {{\n{PAR}\n}}"), "await t()\n m +%= 1"),
        ),
        (
            "task-twice",
            on_e(
                &format!("task t() {{\n{PAR}\n}}"),
                "await t()\n m +%= 1\n await t()\n m +%= 100",
            ),
        ),
        (
            "later-returns",
            on_e(
                "",
                "par {\n wait 1\n n +%= 1\n } with {\n wait 4\n return\n }\n n +%= 100",
            ),
        ),
        (
            "later-breaks",
            on_e(
                "",
                "loop {
  par {
    wait 1
    n +%= 1
  } with {
    wait 4
    break
  }
}
n +%= 100
wait 2",
            ),
        ),
        (
            "wait-until-first",
            on_e(
                "",
                "par {\n wait until i % 2 == 0\n } with {\n wait until i % 7 == 0\n n +%= i as u16\n }",
            ),
        ),
        (
            "after-the-par",
            on_e("", &format!("{PAR}\nwait 3\nm +%= n")),
        ),
    ];
    let cases: Vec<_> = cases
        .into_iter()
        .map(|(name, src)| (name, src, ticks(40)))
        .collect();
    all_agree("busy-shapes", &cases);
}

/// A `par` in a task body lowered once for the handler's two awaits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_shared_tasks_par_keeps_its_handler_busy() {
    let src = on_e(
        "task t(k: u16) {
  par {
    wait 1
    n +%= k
  } with {
    wait 4
    n +%= k *% 10
  }
}",
        "await t(1)\n m +%= 1\n await t(100)\n m +%= 100",
    );
    crate::task_shares::shared_agrees("busy-shared", &src, &ticks(40), &[("t", 1)]);
}

/// An event with a value, a single actor, a pool of them (one killed while
/// busy) and `on hit`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_actors_and_hits_are_busy_through_a_par() {
    let payload = format!(
        "{HEAD}event E(k: u8)
scene S {{
  on E(k) {{
    yield
    par {{
      wait 1
      n +%= k as u16
    }} with {{
      wait 4
      n +%= k as u16 *% 100
    }}
  }}
  loop {{
    i += 1
    emit E(i)
    yield
  }}
}}
start S
"
    );
    let single = format!(
        "{HEAD}event E
actor T 8x8 {{
  on E {{
    yield
    par {{\n wait 1\n n +%= 1\n }} with {{\n wait 4\n n +%= 100\n }}
  }}
  loop {{ yield }}
}}
scene S {{
  spawn T(pos: (0, 0))
  loop {{
    emit E
    yield
  }}
}}
start S
"
    );
    let pooled = format!(
        "{HEAD}event E(k: u8)
actor T 8x8 {{
  v: u8 = 1
  on E(k) {{
    yield
    par {{
      wait 1
      n +%= k as u16 +% v as u16
    }} with {{
      wait 4
      n +%= k as u16 *% v as u16
    }} finally {{
      m +%= k as u16
    }}
  }}
  loop {{ yield }}
}}
pool ts: T[3]
scene S {{
  spawn T(pos: (0, 0), v: 3) in ts
  spawn T(pos: (8, 0), v: 5) in ts
  loop {{
    i += 1
    emit E(i)
    yield
    if i == 8 {{ if let t = ts.first {{ kill t }} }}
    if i == 12 {{ spawn T(pos: (16, 0), v: 7) in ts }}
  }}
}}
start S
"
    );
    let hit = format!(
        "{HEAD}actor B 8x8 {{
  loop {{ yield }}
}}
actor T 8x8 {{
  on hit B as b {{
    yield
    par {{
      wait 1
      n +%= 1
    }} with {{
      wait 4
      n +%= 100
    }} finally {{
      m +%= 1
    }}
  }}
  loop {{ yield }}
}}
pool ts: T[2]
pool bs: B[1]
scene S {{
  spawn B(pos: (4, 0)) in bs
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
}}
start S
"
    );
    all_agree(
        "busy-actors",
        &[
            ("payload", payload, ticks(30)),
            ("single", single, ticks(30)),
            ("pooled", pooled, ticks(30)),
            ("hit", hit, ticks(30)),
        ],
    );
}

/// The walked triggers, whose idle record is not null, and the scripts
/// nothing fires again: scene and actor mains.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walked_handlers_and_mains_through_a_par() {
    let scene = |head: &str| {
        format!(
            "{HEAD}scene S {{
  {head} {{
    yield
    {PAR}
  }}
  loop {{
    i += 1
    yield
  }}
}}
start S
"
        )
    };
    let pooled = |head: &str| {
        format!(
            "{HEAD}actor T 8x8 {{
  {head} {{
    yield
    {PAR}
  }}
  loop {{ yield }}
}}
pool ts: T[2]
scene S {{
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
}}
start S
"
        )
    };
    let mains = format!(
        "{HEAD}actor T 8x8 {{
  {PAR}
  m +%= 1
  {PAR}
}}
pool ts: T[2]
scene S {{
  spawn T(pos: (0, 0)) in ts
  every frame {{ i += 1 }}
  {PAR}
  spawn T(pos: (8, 0)) in ts
  {PAR}
}}
start S
"
    );
    all_agree(
        "busy-walked",
        &[
            ("press", scene("on press a"), presses(30)),
            ("release", scene("on release a"), presses(30)),
            ("frame", scene("every frame"), ticks(30)),
            ("every", scene("every 2"), ticks(30)),
            ("pooled-press", pooled("on press a"), presses(30)),
            ("pooled-release", pooled("on release a"), presses(30)),
            ("pooled-frame", pooled("every frame"), ticks(30)),
            ("pooled-every", pooled("every 2"), ticks(30)),
            ("mains", mains, ticks(30)),
        ],
    );
}

/// A parked handler under a suspension, and one that suspends others while
/// its first branch is done: its trigger stays ignored either way.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_busy_handlers_under_suspensions() {
    let frozen = format!(
        "{HEAD}event E
actor T 8x8 {{
  on E {{
    yield
    {PAR}
  }}
  loop {{ yield }}
}}
pool ts: T[2]
scene S {{
  on E {{
    yield
    {PAR}
  }}
  spawn T(pos: (0, 0)) in ts
  loop {{
    i += 1
    if i % 6 == 3 {{ suspend others {{ wait 3 }} }}
    emit E
    yield
  }}
}}
start S
"
    );
    let own = on_e(
        "",
        "par {
  wait 1
} with {
  wait 1
  suspend others {
    wait 3
  }
  n +%= 1
}",
    );
    all_agree(
        "busy-parked-suspended",
        &[("frozen", frozen, ticks(40)), ("own", own, ticks(40))],
    );
}
