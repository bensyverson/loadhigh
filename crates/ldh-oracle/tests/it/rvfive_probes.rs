//! Review rvfive's probes of commits 0f400cb3 and 38d18bf3: parked and
//! tracked handlers under kills, recycles, scene changes, hits, tasks and
//! suspensions. Each asserts that the ROM agrees with the interpreter.

use crate::busy_handlers::{HEAD, all_agree, presses};
use crate::rv114_probes::ticks;

const PAR_FINALLY: &str = "yield
    par {
      race {
        wait 1
      } with {
        wait 20
      } finally {
        m +%= 1
      }
      n +%= 1
    } with {
      par {
        wait 2
      } with {
        wait 9
      } finally {
        m +%= 10
      }
      n +%= 2
    } finally {
      m +%= 100
    }";

/// An actor pool whose handler `head` is parked, and `main` doing `act`
/// at tick `at`.
fn ends(pool: &str, head: &str, act: &str, at: u32) -> String {
    format!(
        "{HEAD}event E
actor T 8x8 {{
  {head} {{
    {PAR_FINALLY}
  }}
  loop {{ yield }}
}}
pool ts: {pool}
scene Z {{
  loop {{ i += 1
    yield }}
}}
scene S {{
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
  loop {{
    i += 1
    if i == {at} {{
      {act}
    }}
    emit E
    yield
  }}
}}
start S
"
    )
}

#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_parked_handlers_ended_from_outside() {
    let kill = "for t in ts { kill t }";
    let respawn = "for t in ts { kill t }\n      yield\n      spawn T(pos: (0, 0)) in ts";
    let recycle = "spawn T(pos: (16, 0)) in ts";
    let mut cases = Vec::new();
    for at in [3, 4, 6, 8, 12] {
        cases.push((format!("kill-{at}"), ends("T[2]", "on E", kill, at)));
        cases.push((format!("respawn-{at}"), ends("T[2]", "on E", respawn, at)));
        cases.push((
            format!("recycle-{at}"),
            ends("T[2] recycle", "on E", recycle, at),
        ));
        cases.push((format!("goto-{at}"), ends("T[2]", "on E", "goto Z", at)));
        cases.push((
            format!("seamless-{at}"),
            ends("T[2]", "on E", "goto Z seamless", at),
        ));
        cases.push((
            format!("fade-{at}"),
            ends("T[2]", "on E", "goto Z seamless fade 4", at),
        ));
        cases.push((
            format!("every-kill-{at}"),
            ends("T[2]", "every 2", kill, at),
        ));
        cases.push((
            format!("frame-goto-{at}"),
            ends("T[2]", "every frame", "goto Z", at),
        ));
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s)| (n.as_str(), s.clone(), ticks(30)))
        .collect();
    all_agree("rvfive-ends", &cases);
}

/// `on hit` parked, with overlapping actors that keep hitting.
#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_parked_on_hit() {
    let hit = |body: &str| {
        format!(
            "{HEAD}actor B 8x8 {{
  loop {{ yield }}
}}
actor T 8x8 {{
  on hit B as b {{
    {body}
  }}
  loop {{ yield }}
}}
pool ts: T[2]
pool bs: B[1]
scene S {{
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (4, 0)) in ts
  spawn B(pos: (2, 0)) in bs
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
        "rvfive-hit",
        &[
            (
                "par",
                hit("yield\n par {\n wait 1\n n +%= 1\n } with {\n wait 4\n n +%= 100\n }"),
                ticks(40),
            ),
            (
                "at-once",
                hit("yield\n par {\n n +%= 1\n } with {\n wait 4\n n +%= 100\n }\n m +%= 1"),
                ticks(40),
            ),
        ],
    );
}

/// Tracked handlers with several statements of branches, in tasks, with
/// a goto, an own kill through an emit, and a kill from the main.
#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_tracked_through_tasks_and_exits() {
    let task = "task t() {
  race {
    wait 5
  } with {
    wait 2
    n +%= 100
  }
  par {
    wait 1
  } with {
    wait 3
    n +%= 1
  }
}";
    let scene = |head: &str, decls: &str, body: &str| {
        format!(
            "{HEAD}var x: bool = false
{decls}
scene Z {{
  loop {{ m +%= 1
    yield }}
}}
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
    let pooled = |head: &str, decls: &str, body: &str, main: &str| {
        format!(
            "{HEAD}{decls}
actor T 8x8 {{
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
  spawn T(pos: (8, 0)) in ts
  loop {{
    i += 1
{main}
    yield
  }}
}}
start S
"
        )
    };
    let respawn = "if i % 9 == 5 { for t in ts { kill t } }
    if i % 9 == 6 { spawn T(pos: (0, 0)) in ts }";
    let wins = "race {\n wait 9\n n +%= 1\n } with {\n wait 2\n n +%= 100\n }";
    let gone = "race {\n wait 9\n } with {\n wait 2\n goto Z\n }";
    let two = "await t()\n m +%= 1\n await t()";
    all_agree(
        "rvf-tr",
        &[
            ("when-task", scene("when x", task, "await t()"), ticks(60)),
            ("every-task", scene("every 3", task, "await t()"), ticks(60)),
            ("when-task-twice", scene("when x", task, two), ticks(60)),
            ("every-task-twice", scene("every 4", task, two), ticks(60)),
            ("when-goto", scene("when x", "", gone), ticks(30)),
            ("every-goto", scene("every 3", "", gone), ticks(30)),
            (
                "pooled-when-respawn",
                pooled("when x", "", wins, respawn),
                ticks(60),
            ),
            (
                "pooled-every-respawn",
                pooled("every 3", "", wins, respawn),
                ticks(60),
            ),
        ],
    );
}

/// Branches under suspensions issued by another kind's actor and by the
/// handler's own branches, and an own kill through an emit after them.
#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_tracked_under_other_suspensions() {
    let pooled = |head: &str, body: &str, period: u8| {
        format!(
            "{HEAD}event K
actor T 8x8 {{
  x: bool = false
  k: u8 = 0
  {head} {{
{body}
  }}
  on K {{ if k == 7 {{ kill self }} }}
  loop {{
    k +%= 1
    if k % 5 == 1 {{ x = true }}
    if k % 5 == 4 {{ x = false }}
    yield
  }}
}}
actor U 8x8 {{
  loop {{
    wait {period}
    suspend others {{ wait 3 }}
  }}
}}
pool ts: T[2]
pool us: U[1]
scene S {{
  spawn T(pos: (0, 0)) in ts
  spawn U(pos: (0, 0)) in us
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
    let own = "race {
  wait 2
  suspend others {
    wait 2
  }
} with {
  wait 3
  suspend others {
    wait 3
  }
  n +%= 1
}";
    let kk = "race {\n wait 9\n } with {\n wait 2\n n +%= 1\n }\n emit K\n n +%= 50\n yield";
    let wins = "race {\n wait 9\n n +%= 1\n } with {\n wait 2\n n +%= 100\n }";
    let mut cases = Vec::new();
    for period in [3, 4, 5, 7] {
        for (name, head) in [("w", "when x"), ("e", "every 3")] {
            cases.push((format!("{name}-wins-{period}"), pooled(head, wins, period)));
            cases.push((format!("{name}-own-{period}"), pooled(head, own, period)));
            cases.push((format!("{name}-kk-{period}"), pooled(head, kk, period)));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s)| (n.as_str(), s.clone(), ticks(60)))
        .collect();
    all_agree("rvf-susp", &cases);
}

/// RED, older than the reviewed commits (v0.1.0 too): a walked handler
/// whose `race` or `par` branches never wait is accepted by the checker
/// and stops the backend with "malformed LIR".
#[test]
#[ignore = "red: review rvfive, to file"]
fn rvfive_branches_that_never_wait() {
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
    let par = "par {\n n +%= 1\n } with {\n n +%= 100\n }\n m +%= 1";
    let race = "race {\n n +%= 1\n } with {\n n +%= 100\n }\n m +%= 1";
    let mut cases = Vec::new();
    for (name, head) in [("press", "on press a"), ("frame", "every frame")] {
        for (shape, body) in [("par", par), ("race", race)] {
            let input = if name == "press" {
                presses(20)
            } else {
                ticks(20)
            };
            cases.push((format!("{name}-{shape}"), scene(head, body), input));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s, i)| (n.as_str(), s.clone(), i.clone()))
        .collect();
    all_agree("rvfive-nowait", &cases);
}
