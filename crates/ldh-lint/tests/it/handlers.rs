//! The lints on what a handler does across ticks: L-HANDLER-WAITS,
//! L-KILL-AFTER-AWAIT, L-HIT-EDGE-WANTS-LEVEL, L-COUNTER-WRAP and
//! L-EVERY-AWAIT-CADENCE.

use crate::support::{GAME, one, silent};

/// The 1-based line of the first line of `src` that contains `needle`.
fn line_of(src: &str, needle: &str) -> usize {
    src.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} in\n{src}"))
        + 1
}

/// `actors` (each kind spawned once by a scene that then idles), then
/// `extra` declarations.
fn game(actors: &str, spawned: &[&str], extra: &str) -> String {
    let spawns: String = spawned.iter().map(|k| format!("  spawn {k}()\n")).collect();
    format!("{GAME}{extra}{actors}scene S {{\n{spawns}  loop {{\n    wait 1\n  }}\n}}\nstart S\n")
}

// ---- L-HANDLER-WAITS ------------------------------------------------------

fn hero(fields: &str, handlers: &str) -> String {
    game(
        &format!("actor Slime 8x8 {{\n}}\nactor Hero 8x8 {{\n{fields}{handlers}}}\n"),
        &["Hero", "Slime"],
        "",
    )
}

#[test]
fn an_on_hit_handler_that_waits_drops_hits() {
    let src = hero(
        "  hp: u8 = 3\n",
        "  on hit Slime {\n    hp -|= 1\n    wait 30\n  }\n",
    );
    let d = one(&src, "L-HANDLER-WAITS");
    let line = line_of(&src, "wait 30");
    assert_eq!(
        d.message,
        format!(
            "handler on hit Slime waits (wait 30 at :{line}); hits during the wait are dropped"
        )
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "set a timer field in the handler and wait in the script, so the handler returns at once"
        )
    );
    assert_eq!(d.item.as_deref(), Some("actor Hero, handler on hit Slime"));
}

#[test]
fn an_on_press_handler_that_awaits_drops_presses() {
    let src = game(
        "actor Hero 8x8 {\n  on press a {\n    await hop()\n  }\n}\n",
        &["Hero"],
        "task hop() {\n  wait 4\n}\n",
    );
    let line = line_of(&src, "await hop()");
    assert_eq!(
        one(&src, "L-HANDLER-WAITS").message,
        format!(
            "handler on press a waits (await hop() at :{line}); presses during the wait are dropped"
        )
    );
}

#[test]
fn a_handler_that_sets_a_timer_the_script_waits_on_is_not_flagged() {
    // The remedy's form: the handler returns at once; the script counts.
    let src = hero(
        "  invuln: u8 = 0\n",
        "  on hit Slime when invuln == 0 {\n    invuln = 30\n  }\n  every frame {\n    invuln -|= 1\n  }\n",
    );
    silent(&src, "L-HANDLER-WAITS");
    // A waiting `every` or `when` handler is not this lint's: no trigger
    // of theirs is a hit or a press.
    let every = game(
        "actor Hero 8x8 {\n  every 30 {\n    wait 2\n  }\n}\n",
        &["Hero"],
        "",
    );
    silent(&every, "L-HANDLER-WAITS");
}

// ---- L-KILL-AFTER-AWAIT ---------------------------------------------------

fn boss(fields: &str, handler: &str) -> String {
    game(
        &format!(
            "actor Boss 8x8 {{\n  hp: u8 = 3\n{fields}{handler}  every frame {{\n    hp -|= 1\n  }}\n}}\n"
        ),
        &["Boss"],
        "task explode() {\n  wait 8\n}\n",
    )
}

#[test]
fn a_kill_after_an_await_in_a_when_handler_is_flagged() {
    let src = boss("", "  when hp == 0 {\n    await explode()\n    kill\n  }\n");
    let d = one(&src, "L-KILL-AFTER-AWAIT");
    let line = src.lines().position(|l| l == "    kill").unwrap() + 1;
    assert_eq!(
        d.message,
        format!(
            "kill at :{line} follows await explode() in handler when hp == 0; the trigger keeps firing while it waits"
        )
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "kill first and spawn the explosion as its own actor, or set a dying field the handler's guard tests"
        )
    );
    // Under a branch after the await, too.
    let nested = boss(
        "",
        "  when hp == 0 {\n    await explode()\n    if true {\n      kill\n    }\n  }\n",
    );
    one(&nested, "L-KILL-AFTER-AWAIT");
}

#[test]
fn a_kill_first_or_a_dying_field_the_guard_tests_is_not_flagged() {
    // Kill first, the explosion its own actor.
    let first = game(
        "actor Boom 8x8 {\n  wait 8\n  kill\n}\nactor Boss 8x8 {\n  hp: u8 = 3\n  when hp == 0 {\n    spawn Boom()\n    kill\n  }\n  every frame {\n    hp -|= 1\n  }\n}\n",
        &["Boss"],
        "",
    );
    silent(&first, "L-KILL-AFTER-AWAIT");
    // A dying field the trigger tests, set before the wait.
    let dying = boss(
        "  dying: bool = false\n",
        "  when hp == 0 && !dying {\n    dying = true\n    await explode()\n    kill\n  }\n",
    );
    silent(&dying, "L-KILL-AFTER-AWAIT");
    // A kill on the other branch from the await follows nothing.
    let apart = boss(
        "",
        "  when hp == 0 {\n    if true {\n      await explode()\n    } else {\n      kill\n    }\n  }\n",
    );
    silent(&apart, "L-KILL-AFTER-AWAIT");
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

#[test]
fn an_unguarded_on_hit_that_changes_a_field_is_flagged() {
    let src = spiked("", "  on hit Spike {\n    hp -|= 1\n  }\n");
    let d = one(&src, "L-HIT-EDGE-WANTS-LEVEL");
    assert_eq!(
        d.message,
        "on hit Spike changes hp with no guard; on hit fires in every tick the pair overlaps, so one touch changes hp in each of its ticks"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "guard the handler with a timer field it sets, on hit Spike when invuln == 0, or kill one of the pair so the touch ends"
        )
    );
    // The remedy names a timer the actor already counts down.
    let timed = spiked(
        "  grace: u8 = 0\n",
        "  on hit Spike {\n    hp = hp - 1\n  }\n  every 2 {\n    grace -|= 1\n  }\n",
    );
    assert_eq!(
        one(&timed, "L-HIT-EDGE-WANTS-LEVEL").remedy.as_deref(),
        Some(
            "guard the handler with a timer field it sets, on hit Spike when grace == 0, or kill one of the pair so the touch ends"
        )
    );
}

#[test]
fn a_guarded_or_killing_on_hit_or_a_plain_set_is_not_flagged() {
    let guarded = spiked(
        "  invuln: u8 = 0\n",
        "  on hit Spike when invuln == 0 {\n    hp -|= 1\n    invuln = 60\n  }\n  every frame {\n    invuln -|= 1\n  }\n",
    );
    silent(&guarded, "L-HIT-EDGE-WANTS-LEVEL");
    let killing = spiked("", "  on hit Spike as s {\n    kill s\n    hp -|= 1\n  }\n");
    silent(&killing, "L-HIT-EDGE-WANTS-LEVEL");
    // Setting a field to a value that does not read it is the same in
    // every tick of the touch.
    let set = spiked(
        "  touched: bool = false\n",
        "  on hit Spike {\n    touched = true\n  }\n",
    );
    silent(&set, "L-HIT-EDGE-WANTS-LEVEL");
}

// ---- L-COUNTER-WRAP -------------------------------------------------------

fn shot_boss(handler: &str, hp: &str) -> String {
    game(
        &format!(
            "actor Shot 8x8 {{\n}}\nactor Boss 8x8 {{\n  hp: {hp} = 3\n{handler}  when hp == 0 {{\n    kill\n  }}\n}}\n"
        ),
        &["Boss", "Shot"],
        "",
    )
}

#[test]
fn an_unguarded_decrement_of_an_unsigned_counter_can_wrap() {
    let src = shot_boss("  on hit Shot as s {\n    kill s\n    hp -= 1\n  }\n", "u8");
    let d = one(&src, "L-COUNTER-WRAP");
    assert_eq!(
        d.message,
        "hp -= 1 in handler on hit Shot can wrap u8 hp past 0 while when hp == 0 is waiting"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("guard it, if hp > 0 { hp -= 1 }, or saturate with hp -|= 1")
    );
    // The item names the handler as written; the message drops the binder.
    assert_eq!(
        d.item.as_deref(),
        Some("actor Boss, handler on hit Shot as s")
    );
}

#[test]
fn a_guarded_saturating_or_signed_decrement_is_not_flagged() {
    silent(
        &shot_boss(
            "  on hit Shot as s {\n    kill s\n    if hp > 0 {\n      hp -= 1\n    }\n  }\n",
            "u8",
        ),
        "L-COUNTER-WRAP",
    );
    silent(
        &shot_boss(
            "  on hit Shot as s {\n    kill s\n    hp -|= 1\n  }\n",
            "u8",
        ),
        "L-COUNTER-WRAP",
    );
    silent(
        &shot_boss("  on hit Shot as s {\n    kill s\n    hp -= 1\n  }\n", "i8"),
        "L-COUNTER-WRAP",
    );
    // A counter nothing waits on reaching 0 is not this lint's.
    let unwatched = game(
        "actor Shot 8x8 {\n}\nactor Boss 8x8 {\n  hp: u8 = 3\n  on hit Shot as s {\n    kill s\n    hp -= 1\n  }\n}\n",
        &["Boss", "Shot"],
        "",
    );
    silent(&unwatched, "L-COUNTER-WRAP");
}

// ---- L-EVERY-AWAIT-CADENCE ------------------------------------------------

const BLINK: &str =
    "var shown: bool = true\ntask blink() {\n  shown = false\n  wait 8\n  shown = true\n}\n";

#[test]
fn an_every_handler_that_awaits_keeps_its_period() {
    let src = game(
        "actor Boss 8x8 {\n  every 30 {\n    await blink()\n  }\n}\n",
        &["Boss"],
        BLINK,
    );
    let d = one(&src, "L-EVERY-AWAIT-CADENCE");
    let line = line_of(&src, "every 30");
    assert_eq!(
        d.message,
        format!(
            "every 30 {{ await blink() }} at :{line}: blink waits 8, and the period stays 30, not 38"
        )
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("if 38 is meant, write loop { await blink(); wait 30 }")
    );
}

#[test]
fn the_remedys_loop_or_a_wait_of_unknown_length_is_not_flagged() {
    let looped = game(
        "actor Boss 8x8 {\n  loop {\n    await blink()\n    wait 30\n  }\n}\n",
        &["Boss"],
        BLINK,
    );
    silent(&looped, "L-EVERY-AWAIT-CADENCE");
    // A task whose wait depends on a branch has no one length to name.
    let branching = game(
        "actor Boss 8x8 {\n  every 30 {\n    await flick()\n  }\n}\n",
        &["Boss"],
        "var shown: bool = true\ntask flick() {\n  if shown {\n    wait 8\n  } else {\n    wait 2\n  }\n}\n",
    );
    silent(&branching, "L-EVERY-AWAIT-CADENCE");
}

// ---- linearity ------------------------------------------------------------

/// `n` kinds, each with one of every form these lints judge, one scene
/// holding them all and a task that suspends the first.
fn many_kinds(n: usize) -> String {
    let mut src = String::from(GAME);
    for i in 0..n {
        let next = (i + 1) % n;
        src += &format!(
            "task t{i}() {{\n  wait 1\n}}\nactor K{i} 8x8 {{\n  hp: u8 = 3\n  on press a {{\n    hp -= 1\n    wait 2\n  }}\n  when hp == 0 {{\n    kill\n  }}\n  every 30 {{\n    await t{i}()\n  }}\n  every frame {{\n    if K{next}.alive && K{next}.pos.x > pos.x {{\n      pos.x += 1\n    }}\n  }}\n  loop {{\n    pos.y += 1\n    wait 3\n  }}\n}}\n"
        );
    }
    src += "task shop() {\n  suspend K0 {\n    wait 60\n  }\n}\nscene S {\n";
    for i in 0..n {
        src += &format!("  spawn K{i}()\n");
    }
    src += "  await shop()\n  loop {\n    wait 1\n  }\n}\nstart S\n";
    src
}

#[test]
#[ignore = "pre-release: asserts a wall-time ratio"]
fn prerelease_timing_the_behavioral_lints_are_linear_in_the_program() {
    let time = |n: usize| {
        let src = many_kinds(n);
        let t = std::time::Instant::now();
        let ds = crate::support::lint(&src);
        let count = |code: &str| ds.iter().filter(|d| d.code.name() == code).count();
        assert_eq!(count("L-COUNTER-WRAP"), n);
        assert_eq!(count("L-HANDLER-WAITS"), n);
        assert_eq!(count("L-EVERY-AWAIT-CADENCE"), n);
        assert_eq!(count("L-WAIT-IN-LOOP-NO-GUARD"), n - 1);
        t.elapsed().as_secs_f64()
    };
    let small = time(100);
    let large = time(400);
    // Linear is about 4 times; quadratic about 16.
    assert!(
        large < 8.0 * small,
        "100 kinds {small:.2}s, 400 kinds {large:.2}s"
    );
}
