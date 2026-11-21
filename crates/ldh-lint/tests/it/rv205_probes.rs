//! Review rv205's probes of the behavioral lints (commit 065885e5): each
//! asserts what 08's message makes true, so a red one is a finding.

use crate::support::{GAME, one, silent, with_code};

/// `actors`, each kind spawned once by a scene that then idles, after
/// `extra` declarations (handlers.rs's `game`).
fn game(actors: &str, spawned: &[&str], extra: &str) -> String {
    let spawns: String = spawned.iter().map(|k| format!("  spawn {k}()\n")).collect();
    format!("{GAME}{extra}{actors}scene S {{\n{spawns}  loop {{\n    wait 1\n  }}\n}}\nstart S\n")
}

fn shot_boss(handler: &str, rest: &str) -> String {
    game(
        &format!(
            "actor Shot 8x8 {{\n}}\nactor Boss 8x8 {{\n  hp: u8 = 3\n  big: bool = false\n{handler}{rest}}}\n"
        ),
        &["Boss", "Shot"],
        "task explode() {\n  wait 8\n}\n",
    )
}

// ---- L-COUNTER-WRAP -------------------------------------------------------

/// An early return on `hp == 0` guards the decrement after it as a
/// `guard hp > 0 else { return }` does.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_counter_wrap_an_early_return_guards_the_decrement() {
    let src = shot_boss(
        "  on hit Shot as s {\n    kill s\n    if hp == 0 {\n      return\n    }\n    hp -= 1\n  }\n",
        "  when hp == 0 {\n    kill\n  }\n",
    );
    silent(&src, "L-COUNTER-WRAP");
}

/// The guard form the lint does accept, for contrast.
#[test]
fn rv205_counter_wrap_a_guard_statement_guards_the_decrement() {
    let src = shot_boss(
        "  on hit Shot as s {\n    kill s\n    guard hp > 0 else {\n      return\n    }\n    hp -= 1\n  }\n",
        "  when hp == 0 {\n    kill\n  }\n",
    );
    silent(&src, "L-COUNTER-WRAP");
}

/// Decrement then test-and-kill in the same handler: a slot that kills
/// itself enters no more handlers that tick (04 §3 ▸ Collision pairs), so
/// hp stops at 0, and nothing is "waiting" on `hp == 0`.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_counter_wrap_a_decrement_then_kill_at_zero_cannot_wrap() {
    let src = shot_boss(
        "  on hit Shot as s {\n    kill s\n    hp -= 1\n    if hp == 0 {\n      kill\n    }\n  }\n",
        "",
    );
    silent(&src, "L-COUNTER-WRAP");
}

// ---- L-KILL-AFTER-AWAIT ---------------------------------------------------

/// The await's path returns, so the kill never follows it.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_kill_after_await_a_returning_branch_is_no_path_to_the_kill() {
    let src = shot_boss(
        "  when hp == 0 {\n    if big {\n      await explode()\n      return\n    }\n    kill\n  }\n",
        "  every frame {\n    hp -|= 1\n  }\n",
    );
    silent(&src, "L-KILL-AFTER-AWAIT");
}

/// A `guard`'s else block must leave, so an await in it never precedes
/// the statements after the guard.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_kill_after_await_a_guard_else_never_precedes_the_kill() {
    let src = shot_boss(
        "  when hp == 0 {\n    guard !big else {\n      await explode()\n      return\n    }\n    kill\n  }\n",
        "  every frame {\n    hp -|= 1\n  }\n",
    );
    silent(&src, "L-KILL-AFTER-AWAIT");
}

// ---- L-HIT-EDGE-WANTS-LEVEL -----------------------------------------------

fn spiked(fields: &str, handler: &str) -> String {
    game(
        &format!(
            "actor Spike 8x8 {{\n}}\nactor Hero 8x8 {{\n  hp: u8 = 3\n{fields}{handler}  every frame {{\n    if hp == 0 {{\n      kill\n    }}\n  }}\n}}\n"
        ),
        &["Hero", "Spike"],
        "",
    )
}

/// The remedy's timer guard written as an `if` in the body: "with no
/// guard" is false.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_hit_edge_a_timer_guard_inside_the_body_is_a_guard() {
    let src = spiked(
        "  invuln: u8 = 0\n",
        "  on hit Spike {\n    if invuln == 0 {\n      hp -|= 1\n      invuln = 60\n    }\n  }\n  every frame {\n    invuln -|= 1\n  }\n",
    );
    silent(&src, "L-HIT-EDGE-WANTS-LEVEL");
}

/// A handler that waits ignores the hits of its wait (04 §2), so one
/// touch does not change hp "in each of its ticks". L-HANDLER-WAITS names
/// this handler already.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_hit_edge_a_waiting_handler_does_not_change_hp_each_tick() {
    let src = spiked("", "  on hit Spike {\n    hp -|= 1\n    wait 60\n  }\n");
    one(&src, "L-HANDLER-WAITS");
    silent(&src, "L-HIT-EDGE-WANTS-LEVEL");
}

// ---- L-VAR-RESET-IN-SCENE -------------------------------------------------

/// A var the scene counts up at its start carries a value between runs
/// of the scene; the remedy (a scene field) would reset it to 0 each time.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_var_reset_a_count_of_the_scenes_runs_is_not_a_reset() {
    let src = format!(
        "{GAME}var visits: u8 = 0\nscene Play {{\n  visits = visits + 1\n  loop {{\n    text \"{{visits}}\" at (1, 1)\n    if held.a {{\n      goto Play\n    }}\n    wait 1\n  }}\n}}\nstart Play\n"
    );
    silent(&src, "L-VAR-RESET-IN-SCENE");
}

/// The scene shows the last run's value before resetting it: the value
/// crosses runs, which a field would lose.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_var_reset_a_read_before_the_reset_sees_the_last_run() {
    let src = format!(
        "{GAME}var last: u8 = 0\nscene Play {{\n  text \"{{last}}\" at (1, 1)\n  last = 0\n  loop {{\n    if held.a {{\n      last += 1\n    }}\n    if held.b {{\n      goto Play\n    }}\n    wait 1\n  }}\n}}\nstart Play\n"
    );
    silent(&src, "L-VAR-RESET-IN-SCENE");
}

// ---- L-WAIT-IN-LOOP-NO-GUARD ----------------------------------------------

/// The loop that waits is the one that awaits the task: while the task
/// suspends, that loop is inside the task and its `wait 90` does not count.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_wait_in_loop_the_issuers_own_loop_is_inside_the_task() {
    let src = format!(
        "{GAME}actor Walker 8x8 {{\n  loop {{\n    pos.x += 1\n    wait 1\n  }}\n}}\nactor OldMan 8x8 {{\n  loop {{\n    wait 90\n    await shop()\n  }}\n}}\npool walkers: Walker[2]\ntask shop() {{\n  suspend walkers {{\n    wait 60\n  }}\n}}\nscene S {{\n  spawn OldMan()\n  spawn Walker() in walkers\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    );
    silent(&src, "L-WAIT-IN-LOOP-NO-GUARD");
}

/// A `loop` counts as a loop (the 08 example's own form).
#[test]
fn rv205_wait_in_loop_sees_a_loop_statement() {
    let src = format!(
        "{GAME}actor Walker 8x8 {{\n  loop {{\n    wait 1\n  }}\n}}\nactor OldMan 8x8 {{\n  loop {{\n    pos.y += 1\n    wait 90\n  }}\n}}\npool walkers: Walker[2]\ntask shop() {{\n  suspend walkers {{\n    wait 60\n  }}\n}}\nscene S {{\n  spawn OldMan()\n  spawn Walker() in walkers\n  await shop()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    );
    one(&src, "L-WAIT-IN-LOOP-NO-GUARD");
}

// ---- L-SPAWN-ORDER-DEPENDENCE ---------------------------------------------

/// The idiomatic `every frame { control(self) }`: the kind moves through
/// its own reference in a proc, and reads the other's pos there.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_spawn_order_a_kind_that_moves_through_a_proc_of_self() {
    let src = format!(
        "{GAME}actor Lift 24x8 {{\n  every frame {{\n    if Hero.alive && Hero.pos.x > pos.x {{\n      pos.x += 1\n    }}\n  }}\n}}\nactor Hero 8x8 {{\n  every frame {{\n    control(self)\n  }}\n}}\nproc control(h: Hero) {{\n  if Lift.alive && Lift.pos.y < h.pos.y {{\n    h.pos.y -= 1\n  }}\n}}\nscene S {{\n  spawn Lift()\n  spawn Hero()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    );
    one(&src, "L-SPAWN-ORDER-DEPENDENCE");
}

/// Both kinds move only in `on hit` (phase 4), after every phase-3 read:
/// each `every frame` sees the other's last-tick pos whatever the order.
#[test]
#[ignore = "rv205 red probe"]
fn rv205_spawn_order_moves_only_in_phase_four_do_not_depend_on_order() {
    let src = format!(
        "{GAME}actor Lift 24x8 {{\n  near: bool = false\n  every frame {{\n    near = Hero.alive && Hero.pos.x > pos.x\n  }}\n  on hit Hero {{\n    pos.x += 1\n  }}\n}}\nactor Hero 8x8 {{\n  near: bool = false\n  every frame {{\n    near = Lift.alive && Lift.pos.y < pos.y\n  }}\n  on hit Lift {{\n    pos.y -= 1\n  }}\n}}\nscene S {{\n  spawn Lift()\n  spawn Hero()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    );
    silent(&src, "L-SPAWN-ORDER-DEPENDENCE");
}

// ---- P13 ------------------------------------------------------------------

/// The suggestion, applied, checks and keeps the `if`'s meaning for a
/// chain one level deeper.
#[test]
fn rv205_p13_a_deeper_chain_is_offered_whole() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  vx: u8 = 0\n  peer: Ball? = none\n}}\npool balls: Ball[2]\nscene S {{\n  let b = spawn Ball() in balls\n  if b != none {{\n    b?.peer?.vx = 1\n  }}\n  wait 1\n}}\nstart S\n"
    );
    let ds = with_code(&src, "L-NONE-TEST");
    assert_eq!(ds.len(), 1, "{ds:#?}");
    let d = &ds[0];
    let mut after = src.clone();
    for e in &d.suggestions {
        after.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    assert!(after.contains("\n  b?.peer?.vx = 1\n  wait 1\n"), "{after}");
    silent(&after, "L-NONE-TEST");
}
