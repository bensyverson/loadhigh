//! The lints on what a handler does across ticks: L-HANDLER-WAITS,
//! L-KILL-AFTER-AWAIT, L-HIT-EDGE-WANTS-LEVEL, L-COUNTER-WRAP and
//! L-EVERY-AWAIT-CADENCE.

use ldh_diag::{Code, Diagnostic};
use ldh_lint::LintOptions;

use crate::support::{GAME, lint_with, one, silent};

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

/// Hero and Slime, Slime's body `slime`, and Hero's fields and handlers.
fn hero_slime(slime: &str, hero_fields: &str, handlers: &str) -> String {
    game(
        &format!("actor Slime 8x8 {{\n{slime}}}\nactor Hero 8x8 {{\n{hero_fields}{handlers}}}\n"),
        &["Hero", "Slime"],
        "",
    )
}

#[test]
fn an_on_hit_handler_whose_hitter_the_other_kind_kills_drops_hits() {
    // The Slime kills itself on the touch, so a hit dropped during the wait
    // is gone for good (ruling: Hundred-twenty-third round 3).
    let src = hero_slime(
        "  on hit Hero {\n    kill\n  }\n",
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
fn an_on_hit_handler_that_kills_its_binder_and_waits_drops_hits() {
    let src = game(
        "actor Shot 8x8 {\n}\nactor Hero 8x8 {\n  on hit Shot as s {\n    kill s\n    await hop()\n  }\n}\n",
        &["Hero", "Shot"],
        "task hop() {\n  wait 4\n}\n",
    );
    let line = line_of(&src, "await hop()");
    assert_eq!(
        one(&src, "L-HANDLER-WAITS").message,
        format!(
            "handler on hit Shot waits (await hop() at :{line}); hits during the wait are dropped"
        )
    );
}

#[test]
fn an_on_hit_handler_whose_hitter_survives_the_touch_is_not_flagged() {
    // Invulnerability frames: the Slime outlives the touch and hits again
    // when the wait ends, so nothing is dropped for good.
    let src = hero_slime(
        "",
        "  hp: u8 = 3\n",
        "  on hit Slime {\n    hp -|= 1\n    wait 30\n  }\n",
    );
    silent(&src, "L-HANDLER-WAITS");
    // A binder that is only read is no consumption either.
    let read = game(
        "actor Shot 8x8 {\n}\nactor Hero 8x8 {\n  on hit Shot as s {\n    pos.x = s.pos.x\n    wait 4\n  }\n}\n",
        &["Hero", "Shot"],
        "",
    );
    silent(&read, "L-HANDLER-WAITS");
    // The other kind's `on hit` kills only under a guard: not consumed.
    let guarded = hero_slime(
        "  on hit Hero when pos.x > 3 {\n    kill\n  }\n",
        "",
        "  on hit Slime {\n    wait 30\n  }\n",
    );
    silent(&guarded, "L-HANDLER-WAITS");
}

#[test]
fn an_on_press_handler_that_waits_is_not_flagged() {
    // A press is not consumed by the handler's wait: the button is still
    // held or pressed again (ruling: Hundred-twenty-third round 3).
    let src = game(
        "actor Hero 8x8 {\n  on press a {\n    await hop()\n  }\n}\n",
        &["Hero"],
        "task hop() {\n  wait 4\n}\n",
    );
    silent(&src, "L-HANDLER-WAITS");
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

/// What `ldh lint --only L-EVERY-AWAIT-CADENCE` reports: the lint is opt-in
/// (ruling: Hundred-twenty-third round 4).
fn cadence(src: &str) -> Vec<Diagnostic> {
    lint_with(
        src,
        &LintOptions {
            only: vec![Code::EveryAwaitCadence],
            ..LintOptions::default()
        },
    )
}

#[test]
fn an_every_handler_that_awaits_is_silent_unless_asked_for() {
    let src = game(
        "actor Boss 8x8 {\n  every 30 {\n    await blink()\n  }\n}\n",
        &["Boss"],
        BLINK,
    );
    silent(&src, "L-EVERY-AWAIT-CADENCE");
    assert_eq!(cadence(&src).len(), 1);
    // `--deny` alone reports nothing the default leaves out.
    let deny = lint_with(
        &src,
        &LintOptions {
            deny: vec![Code::EveryAwaitCadence],
            ..LintOptions::default()
        },
    );
    assert!(deny.iter().all(|d| d.code != Code::EveryAwaitCadence));
}

#[test]
fn an_every_handler_that_awaits_keeps_its_period() {
    let src = game(
        "actor Boss 8x8 {\n  every 30 {\n    await blink()\n  }\n}\n",
        &["Boss"],
        BLINK,
    );
    let ds = cadence(&src);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    let d = &ds[0];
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
    assert!(cadence(&looped).is_empty());
    // A task whose wait depends on a branch has no one length to name.
    let branching = game(
        "actor Boss 8x8 {\n  every 30 {\n    await flick()\n  }\n}\n",
        &["Boss"],
        "var shown: bool = true\ntask flick() {\n  if shown {\n    wait 8\n  } else {\n    wait 2\n  }\n}\n",
    );
    assert!(cadence(&branching).is_empty());
}

// ---- linearity ------------------------------------------------------------

/// `n` kinds, scenes and suspends: kind `K{i}` has one of every form these
/// lints judge, scene `S{i}` holds it and awaits a task that suspends the
/// next kind, and the scenes run in a chain.
fn many_kinds(n: usize) -> String {
    let mut src = String::from(GAME);
    for i in 0..n {
        let (next, prev) = ((i + 1) % n, (i + n - 1) % n);
        src += &format!(
            "task t{i}() {{\n  wait 1\n}}\nactor K{i} 8x8 {{\n  hp: u8 = 3\n  on hit K{next} as s {{\n    kill s\n    hp -= 1\n    wait 2\n  }}\n  when hp == 0 {{\n    kill\n  }}\n  every 30 {{\n    await t{i}()\n  }}\n  every frame {{\n    if K{next}.alive && K{next}.pos.x > pos.x && K{prev}.alive && K{prev}.pos.x > pos.x {{\n      pos.x += 1\n    }}\n  }}\n  loop {{\n    pos.y += 1\n    wait 3\n  }}\n}}\ntask shop{i}() {{\n  suspend K{next} {{\n    wait 60\n  }}\n}}\n"
        );
    }
    for i in 0..n {
        src += &format!("scene S{i} {{\n  spawn K{i}()\n  await shop{i}()\n");
        src += &if i + 1 < n {
            format!("  goto S{}\n}}\n", i + 1)
        } else {
            "  loop {\n    wait 1\n  }\n}\n".to_string()
        };
    }
    src + "start S0\n"
}

/// The seconds `ldh_lint::lint` alone takes on `src`, the checks outside
/// the clock, and what it finds.
fn lint_seconds(src: &str) -> (f64, Vec<Diagnostic>) {
    let files = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    let game = ldh_check::parse_game(
        &files,
        &ldh_check::CheckOptions {
            target: None,
            deny_warnings: false,
        },
    )
    .expect("the target settles");
    let check = game.check();
    assert!(
        !check.report.has_errors(),
        "{:#?}",
        check.report.diagnostics
    );
    let typed = check
        .checked
        .as_ref()
        .and_then(|c| c.runnable())
        .expect("a runnable program");
    let t = std::time::Instant::now();
    let ds = ldh_lint::lint(&game.parses, typed);
    (t.elapsed().as_secs_f64(), ds)
}

#[test]
#[ignore = "pre-release: asserts a wall-time ratio"]
fn prerelease_timing_the_behavioral_lints_are_linear_in_the_program() {
    let time = |n: usize| {
        let src = many_kinds(n);
        // The best of three, so a busy core does not fail the ratio.
        let mut best = f64::MAX;
        for _ in 0..3 {
            let (secs, ds) = lint_seconds(&src);
            let count = |code: &str| ds.iter().filter(|d| d.code.name() == code).count();
            assert_eq!(count("L-COUNTER-WRAP"), n);
            assert_eq!(count("L-HANDLER-WAITS"), n);
            assert_eq!(count("L-EVERY-AWAIT-CADENCE"), n);
            assert_eq!(count("L-WAIT-IN-LOOP-NO-GUARD"), n);
            assert_eq!(count("L-SPAWN-ORDER-DEPENDENCE"), n);
            best = best.min(secs);
        }
        best
    };
    let small = time(100);
    let large = time(400);
    // Linear is about 4 times; quadratic about 16.
    assert!(
        large < 8.0 * small,
        "100 kinds {small:.4}s, 400 kinds {large:.4}s"
    );
}
