//! Review rv38's probes of bd32645 (question 366 (a)): each `finally`
//! counts its runs (`fin += 1`), so a body run twice shows, which
//! kill366.rs's `fin = …` assignments could not.

use ldh_interp::RunError;
use ldh_ir::Button::A;
use ldh_ir::TraceRecord;

use crate::support::input;

/// `E`, the one actor of pool `es`, runs `BODY` on a press of A (tick 1).
/// `doom()` kills every `E` through the pool; `zap(z)` kills `z`; spawning
/// `K` runs `doom()` in its default; `Z`'s default kills `Z` itself through
/// `zap(self)`. The scene runs `SCENE` at its start.
const PROGRAM: &str = "game T { target: dmg, edition: 1 }
var after: u8 = 0
var fin: u8 = 0
var g: u8 = 5
pool es: E[1]
pool zs: Z[1]
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
proc zap(z: Z) -> u8 {
  kill z
  return 1
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
actor Z 8x8 {
  x: u8 = zap(self)
  loop { yield }
}
actor E 8x8 {
  on press a {
    BODY
  }
  loop { yield }
}
scene S {
  spawn E in es
  SCENE
  loop { yield }
}
start S
";

fn program(body: &str, scene: &str) -> String {
    PROGRAM.replace("BODY", body).replace("SCENE", scene)
}

/// The run of `src` for four ticks, A pressed in tick 1, asserting it
/// checks clean.
fn checked_run(src: &str) -> Result<Vec<TraceRecord>, RunError> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let checked = ldh_check::check(&files);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(errors.is_empty(), "the checker's errors: {errors:?}");
    ldh_interp::trace(&checked.program, &input(4, &[(1, &[A])]))
}

fn var(r: &[TraceRecord], name: &str) -> Vec<i64> {
    r.iter().map(|x| x.vars[name]).collect()
}

/// Every shape of a statement that kills its slot through other code,
/// inside races and `par`s: the trail stops there, nothing after it runs,
/// and each `finally` runs exactly once.
#[test]
fn each_finally_runs_once_when_a_statement_kills_its_slot() {
    for (body, fin, g) in [
        // The first branch's spawn kills at the race's entry.
        (
            "race {\n spawn K\n after = 1\n } with {\n wait 9\n } finally {\n fin += 1\n }",
            [0, 1, 1, 1],
            5,
        ),
        // The same a tick later, from a resumed branch.
        (
            "race {\n yield\n spawn K\n after = 1\n } with {\n wait 9\n } finally {\n fin += 1\n }",
            [0, 0, 1, 1],
            5,
        ),
        // A `kill` through the pool of the trail's own slot, no call.
        (
            "race {\n for e in es {\n kill e\n }\n after = 1\n } with {\n wait 9\n } finally {\n fin += 1\n }",
            [0, 1, 1, 1],
            5,
        ),
        // Nested races: the inner `finally` then the outer, once each.
        (
            "race {\n race {\n spawn K\n after = 1\n } with {\n wait 9\n } finally {\n fin += 1\n }\n } with {\n wait 9\n } finally {\n fin += 10\n }",
            [0, 11, 11, 11],
            5,
        ),
        // The second branch kills; the first is waiting.
        (
            "race {\n wait 9\n } with {\n spawn K\n after = 1\n } finally {\n fin += 1\n }",
            [0, 1, 1, 1],
            5,
        ),
        // A `par`'s first branch kills: the second never starts.
        (
            "par {\n spawn K\n after = 1\n } with {\n g = 7\n } finally {\n fin += 1\n }",
            [0, 1, 1, 1],
            5,
        ),
        // A `par`'s second branch kills after the first ran.
        (
            "par {\n g = 7\n } with {\n spawn K\n after = 1\n } finally {\n fin += 1\n }",
            [0, 1, 1, 1],
            7,
        ),
        // A loop's body: no `after += 10` past the loop either.
        (
            "loop {\n spawn K\n after += 1\n break\n }\n after += 10",
            [0, 0, 0, 0],
            5,
        ),
    ] {
        let r = checked_run(&program(body, "")).unwrap_or_else(|e| panic!("{body}: {e:?}"));
        assert_eq!(var(&r, "after"), [0, 0, 0, 0], "{body}");
        assert_eq!(var(&r, "fin"), fin, "{body}");
        assert_eq!(var(&r, "g")[3], g, "{body}");
    }
}

/// F3: a spawned actor's field default calls a proc that kills the new
/// actor through a reference (`x: u8 = zap(self)`). It checks clean, and
/// the run stops with Unsupported("a call in an expression that stops its
/// trail"): control.rs ▸ kill_stmt returns Flow::Stop for a reference to
/// the running owner, the proc's body stops, and lifecycle.rs ▸
/// start_fields turns the Stopped into that Unsupported (outside_trail),
/// since a default has no trail. Not bd32645's: kill_stmt stopped on its
/// own owner before it; bd32645's slot test gives the same stop. 04 says
/// nothing of a default that kills its own actor; the spawner's trail did
/// not lose its slot, so it should go on (the new actor dead from the
/// statement, freed in phase 5), or the checker should refuse the program.
#[test]
#[ignore = "rv38 F3"]
fn f3_a_default_that_kills_its_own_actor_does_not_stop_the_run() {
    let r = checked_run(&program("yield", "spawn Z in zs\n  after = 1"));
    assert!(
        matches!(&r, Ok(r) if var(r, "after")[0] == 1),
        "{:?}",
        r.map(|r| var(&r, "after"))
    );
}
