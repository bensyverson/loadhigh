//! Review rv97's probes of commits 38d56c5f (`cut`, `allow tear { }`,
//! rv95's say share and mapless cut) and 22b6930a (optional chaining).
//! Each test asserts what the design gives; a red one is a finding.

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn shaped(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape)
}

fn three_texts(indent: &str) -> String {
    let long = "x".repeat(60);
    (0..3)
        .map(|r| format!("{indent}text \"{long}\" at (0, {r})\n"))
        .collect()
}

#[track_caller]
fn torn_at(src: &str, ticks: u32, tick: u32) {
    match shaped(src, ticks) {
        Err(RunError::Debug {
            tick: t,
            check: DebugCheck::UnallowedTear,
        }) if t == tick => {}
        other => panic!("expected the tear's debug check at tick {tick}, got {other:?}"),
    }
}

fn vars(src: &str, ticks: u32, name: &str) -> Vec<i64> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[]))
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|r| r.vars[name])
        .collect()
}

// ---- allow tear { } ------------------------------------------------------

/// An actor waiting inside `allow tear { race { … } }` is killed in tick
/// 2; its trail is aborted in phase 5, outside any run. The scene's three
/// texts in tick 3 are not inside any `allow tear`, so they tear unopted.
#[test]
fn a_killed_actors_allow_tear_does_not_leak_into_later_ticks() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n  allow tear {{\n    race {{ wait 99 }} with {{ wait 99 }}\n  }}\n}}\nvar a: A? = none\nscene Level {{\n  a = spawn A\n  wait 2\n  if let q = a {{\n    kill q\n  }}\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at(&src, 6, 3);
}

/// The control: the same program with no `allow tear` tears at tick 3.
#[test]
fn control_a_killed_actor_without_allow_tear() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n  race {{ wait 99 }} with {{ wait 99 }}\n}}\nvar a: A? = none\nscene Level {{\n  a = spawn A\n  wait 2\n  if let q = a {{\n    kill q\n  }}\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at(&src, 6, 3);
}

/// A scene left by a `goto` while waiting inside `allow tear { race }`:
/// the new scene's writes are not inside any block.
#[test]
fn a_goto_out_of_an_allow_tear_race_does_not_opt_the_next_scene_in() {
    let src = format!(
        "{GAME}scene One {{\n  every frame {{\n    if ticks == 1 {{\n      goto Two\n    }}\n  }}\n  allow tear {{\n    race {{ wait 99 }} with {{ wait 99 }}\n  }}\n}}\nscene Two {{\n  wait 1\n{}  wait 9\n}}\nstart One\n",
        three_texts("  ")
    );
    torn_at(&src, 8, 3);
}

/// The control: the same `goto` with no `allow tear`.
#[test]
fn control_a_goto_out_of_a_race() {
    let src = format!(
        "{GAME}scene One {{\n  every frame {{\n    if ticks == 1 {{\n      goto Two\n    }}\n  }}\n  race {{ wait 99 }} with {{ wait 99 }}\n}}\nscene Two {{\n  wait 1\n{}  wait 9\n}}\nstart One\n",
        three_texts("  ")
    );
    torn_at(&src, 8, 3);
}

/// A race outside any `allow tear` whose losing branch waits inside
/// `allow tear { race { … } }`: the race's own `finally`, outside the
/// block, is not opted in when the first branch wins in tick 2.
#[test]
fn a_races_finally_outside_the_block_is_not_opted_in_by_a_losing_branch() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  race {{\n    wait 1\n  }} with {{\n    allow tear {{\n      race {{ wait 99 }} with {{ wait 99 }}\n    }}\n  }} finally {{\n{}  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    torn_at(&src, 6, 2);
}

/// The control: no `allow tear` in the losing branch.
#[test]
fn control_a_races_finally_with_no_allow_tear() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  race {{\n    wait 1\n  }} with {{\n    race {{ wait 99 }} with {{ wait 99 }}\n  }} finally {{\n{}  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    torn_at(&src, 6, 2);
}

// ---- cut -----------------------------------------------------------------

/// 04 §7's table: a cut's suspension lifts "at the start of this tick's
/// phase 3", as a `suspend others { wait 1 }` issued in the same tick
/// lifts at the issuer's turn in phase 3. So P's `every 2`, frozen at
/// phase 2 of the resume tick either way, counts the same under both.
#[test]
fn a_bare_cut_lifts_its_suspension_at_phase_3_as_suspend_others_does() {
    let prog = |stmt: &str| {
        format!(
            "{GAME}var n: u8 = 0\nvar m: u8 = 0\nactor P 8x8 {{\n  every 2 {{\n    n += 1\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn P\n  wait 3\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let suspend = vars(&prog("suspend others {\n    wait 1\n  }"), 14, "n");
    let cut = vars(&prog("cut { m = 1 }"), 14, "n");
    assert_eq!(cut, suspend);
}

/// A `goto` in a faded cut's body hands its fade-in to the scene it
/// starts, B; B leaves for C in its first tick by a plain `goto`, whose
/// start is a scene start like any (no suspension carried over), so C's
/// `every frame` counts from C's first tick, tick 7.
#[test]
fn a_fade_in_does_not_outlive_the_scene_it_was_handed_to() {
    let src = format!(
        "{GAME}var c: u8 = 0\nscene A {{\n  wait 1\n  cut fade 4 {{ goto B }}\n}}\nscene B {{\n  goto C\n  loop {{ yield }}\n}}\nscene C {{\n  every frame {{\n    c += 1\n  }}\n  loop {{ yield }}\n}}\nstart A\n"
    );
    let c = vars(&src, 12, "c");
    assert_eq!(c, [0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5]);
}

// ---- optional chaining ------------------------------------------------------

const HEAD: &str = "game T { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  xs: u8[2] = [4, 5]
  next: K? = none
  loop { yield }
}
pool ks: K[2]
var x: u8 = 0
var y: u8 = 0
var b: bool = false
";

fn chain(body: &str) -> Result<TraceRecord, RunError> {
    let src = format!(
        "{HEAD}scene S {{\n  spawn K in ks\n  yield\n  {body}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(3, &[])).map(|r| r.last().cloned().expect("a record"))
}

/// A `match` on an empty chain with a binding arm: whatever the binder
/// holds, a checked program runs (no typed stop, no panic).
#[test]
fn a_match_binding_an_empty_chain_runs() {
    let r = chain("match ks[1]?.hp {\n    3 => { x = 2 }\n    n => { b = true }\n  }");
    assert!(r.is_ok(), "{r:?}");
}

/// An index after an absent link is not evaluated (04 §6, Revision 178):
/// a division by zero there never faults. (A proc such as `rand` cannot
/// stand in an index, D-PROC-IN-EXPRESSION, so a debug check is the only
/// effect an index read can have.)
#[test]
fn a_faulting_index_after_an_absent_link_is_not_evaluated() {
    let r = chain("x = ks[1]?.xs[10 / y] ?? 6");
    assert_eq!(r.map(|r| r.vars["x"]).ok(), Some(6));
}

/// A write through an empty chain whose right side is a `rand`: 04 §6
/// says such a right side is evaluated first, before the links are
/// tested, so the next draw differs from a run with no write.
#[test]
fn a_rand_right_side_of_an_empty_chains_write_is_evaluated() {
    let with = chain("ks[1]?.hp = rand(0, 255)\n  y = rand(0, 255)").unwrap();
    let without = chain("y = rand(0, 255)").unwrap();
    assert_ne!(with.vars["y"], without.vars["y"]);
}

/// Deep chains stay within the stack or stop typed.
#[test]
fn a_deep_default_chain_does_not_overflow() {
    let rhs = vec!["ks[1]?.hp"; 200].join(" ?? ");
    match chain(&format!("x = {rhs} ?? 7")) {
        Ok(r) => assert_eq!(r.vars["x"], 7),
        Err(RunError::Limit { .. }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn a_deep_link_chain_does_not_overflow() {
    let links = "?.next".repeat(200);
    match chain(&format!("x = ks[0]{links}?.hp ?? 7")) {
        Ok(r) => assert_eq!(r.vars["x"], 7),
        Err(RunError::Limit { .. }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// The platformer's F1 and F5 pass through `set walkers[i]?.…`: both
/// walkers are present at tick 2 and the writes land, so F1–F8 pass
/// through the chains, not past them.
#[test]
fn the_platformers_chain_sets_land() {
    use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};
    let mut source =
        std::fs::read_to_string(crate::support::fixtures().join("programs/plat.ldh")).unwrap();
    source.push_str(
        "\ntest G \"chain sets land\" in Level {\n  tick 2\n  expect walkers[0]?.squashed == false\n  set walkers[1]?.squashed = true\n  expect walkers[1]?.squashed == true\n  set walkers[1]?.pos = (40, 120)\n  expect walkers[1]?.pos == (40, 120)\n}\n",
    );
    let files = parse_clean("plat.ldh", &source);
    let checked = crate::support::check(&files);
    let options = TestOptions {
        only: Some("G".into()),
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    let got: Vec<_> = run
        .reports
        .iter()
        .map(|r| (r.name.clone(), r.outcome.clone()))
        .collect();
    assert_eq!(got, [("G".to_owned(), TestOutcome::Passed)]);
}
