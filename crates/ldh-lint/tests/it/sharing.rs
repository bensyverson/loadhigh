//! The lints on state and time two owners share: L-VAR-RESET-IN-SCENE,
//! L-WAIT-IN-LOOP-NO-GUARD and L-SPAWN-ORDER-DEPENDENCE.

use crate::support::{GAME, one, silent};

fn line_of(src: &str, needle: &str) -> usize {
    src.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} in\n{src}"))
        + 1
}

// ---- L-VAR-RESET-IN-SCENE -------------------------------------------------

const PLAY: &str = "scene Play {\n  combo = 0\n  loop {\n    if held.a {\n      combo += 1\n    }\n    text \"{combo}\" at (1, 1)\n    wait 1\n  }\n}\n";

#[test]
fn a_var_reset_at_a_scenes_start_and_read_only_there_is_a_scene_field() {
    let src = format!("{GAME}var combo: u8 = 0\n{PLAY}start Play\n");
    let d = one(&src, "L-VAR-RESET-IN-SCENE");
    assert_eq!(
        d.message,
        "var combo is set at scene Play's start and read only in Play"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "make it a field of scene Play, which starts at its default each time Play does; a proc that reads it needs it top-level"
        )
    );
    assert_eq!(d.primary.line, 2);
}

#[test]
fn a_scene_field_or_a_var_another_owner_reads_or_one_not_reset_is_not_flagged() {
    // The remedy's form.
    let field = format!(
        "{GAME}{}start Play\n",
        PLAY.replace(
            "scene Play {\n  combo = 0\n",
            "scene Play {\n  combo: u8 = 0\n"
        )
    );
    silent(&field, "L-VAR-RESET-IN-SCENE");
    // Read by a second scene: the var carries a value between them.
    let shared = format!(
        "{GAME}var combo: u8 = 0\n{}scene Over {{\n  text \"{{combo}}\" at (1, 1)\n  wait 1\n}}\nstart Play\n",
        PLAY.replace(
            "    wait 1\n  }\n}\n",
            "    wait 1\n    if combo > 9 {\n      goto Over\n    }\n  }\n}\n"
        )
    );
    silent(&shared, "L-VAR-RESET-IN-SCENE");
    // Not set at the start: its value carries from one run of Play to the next.
    let kept = format!(
        "{GAME}var combo: u8 = 0\n{}start Play\n",
        PLAY.replace("  combo = 0\n", "")
    );
    silent(&kept, "L-VAR-RESET-IN-SCENE");
    // Set only after a wait is not at the start.
    let late = format!(
        "{GAME}var combo: u8 = 0\n{}start Play\n",
        PLAY.replace("  combo = 0\n", "  wait 1\n  combo = 0\n")
    );
    silent(&late, "L-VAR-RESET-IN-SCENE");
}

// ---- L-WAIT-IN-LOOP-NO-GUARD ----------------------------------------------

fn town(set: &str) -> String {
    format!(
        "{GAME}actor Walker 8x8 {{\n  loop {{\n    pos.x += 1\n    wait 1\n  }}\n}}\nactor OldMan 8x8 {{\n  loop {{\n    pos.y += 1\n    wait 90\n  }}\n}}\npool walkers: Walker[2]\ntask shop() {{\n  suspend {set} {{\n    wait 60\n  }}\n}}\nscene S {{\n  spawn OldMan()\n  spawn Walker() in walkers\n  await shop()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    )
}

#[test]
fn a_loop_wait_in_an_actor_a_suspend_leaves_out_counts_on() {
    let src = town("walkers");
    let d = one(&src, "L-WAIT-IN-LOOP-NO-GUARD");
    let line = line_of(&src, "wait 90");
    assert_eq!(
        d.message,
        format!(
            "wait 90 in actor OldMan's loop at :{line} counts on while task shop suspends walkers, a set that leaves OldMan out"
        )
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("add OldMan to the suspended set, or use suspend others")
    );
    assert_eq!(d.item.as_deref(), Some("actor OldMan"));
}

#[test]
fn a_suspended_set_that_names_the_actor_or_suspend_others_is_not_flagged() {
    silent(&town("walkers, OldMan"), "L-WAIT-IN-LOOP-NO-GUARD");
    silent(&town("others"), "L-WAIT-IN-LOOP-NO-GUARD");
    // An actor no scene that runs the task can hold is not left out.
    let apart = town("walkers").replace("  spawn OldMan()\n", "")
        + "scene Far {\n  spawn OldMan()\n  wait 1\n}\n";
    silent(&apart, "L-WAIT-IN-LOOP-NO-GUARD");
}

// ---- L-SPAWN-ORDER-DEPENDENCE ---------------------------------------------

fn pair(hero_reads: &str) -> String {
    format!(
        "{GAME}actor Lift 24x8 {{\n  every frame {{\n    if Hero.alive && Hero.pos.x > pos.x {{\n      pos.x += 1\n    }}\n  }}\n}}\nactor Hero 8x8 {{\n  every frame {{\n{hero_reads}    pos.x += 1\n  }}\n}}\nscene S {{\n  spawn Lift()\n  spawn Hero()\n  loop {{\n    wait 1\n  }}\n}}\nstart S\n"
    )
}

#[test]
fn two_kinds_that_read_each_others_pos_every_frame_depend_on_kind_order() {
    let src = pair("    if Lift.alive && Lift.pos.y < pos.y {\n      pos.y -= 1\n    }\n");
    let d = one(&src, "L-SPAWN-ORDER-DEPENDENCE");
    assert_eq!(
        d.message,
        "Lift and Hero read each other's pos in every frame; which sees the other's new value depends on kind order"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "read the other's pos in only one of them, or move the shared step into the scene's script"
        )
    );
    // Through a fn the handler calls, too.
    let through = format!(
        "{}fn lift_y(l: Lift) -> px {{\n  return l.pos.y\n}}\n",
        pair("    if Lift.alive && lift_y(Lift) < pos.y {\n      pos.y -= 1\n    }\n")
    );
    one(&through, "L-SPAWN-ORDER-DEPENDENCE");
}

#[test]
fn a_read_in_only_one_of_the_pair_is_not_flagged() {
    silent(&pair(""), "L-SPAWN-ORDER-DEPENDENCE");
}
