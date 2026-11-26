//! The lints on what a scene or an actor does: L-TEXT-ON-BG-SCROLLING,
//! L-SAVE-WITHOUT-HAS, L-SHARED-CURSOR, L-DIVIDE-IN-LOOP, L-HARDCODED-MAP
//! and L-WORD-WIDER-THAN-BOX.

use crate::support::{GAME, one, silent};

// ---- L-TEXT-ON-BG-SCROLLING -----------------------------------------------

fn stage(settings: &str, body: &str) -> String {
    format!(
        "{GAME}scene Stage {{\n{settings}{body}  loop {{\n    camera.x += 1\n    wait 1\n  }}\n}}\nstart Stage\n"
    )
}

#[test]
fn text_on_bg_in_a_scene_whose_camera_moves_scrolls_away() {
    let src = stage("  hud bottom 2\n", "  text \"PAUSE\" at (7, 8) on bg\n");
    let d = one(&src, "L-TEXT-ON-BG-SCROLLING");
    assert_eq!(
        d.message,
        "text \"PAUSE\" at (7, 8) on bg in scene Stage, whose camera moves; the text scrolls away"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("draw it with on fixed in a row scene Stage declares, such as row 16")
    );
    assert_eq!(d.item.as_deref(), Some("scene Stage"));
}

#[test]
fn the_remedy_names_the_declared_row_nearest_the_text_and_none_without_one() {
    let top = stage("  hud top 1\n", "  text \"PAUSE\" at (7, 8) on bg\n");
    assert_eq!(
        one(&top, "L-TEXT-ON-BG-SCROLLING").remedy.as_deref(),
        Some("draw it with on fixed in a row scene Stage declares, such as row 0")
    );
    let bare = stage("", "  text \"PAUSE\" at (7, 8) on bg\n");
    assert_eq!(one(&bare, "L-TEXT-ON-BG-SCROLLING").remedy, None);
}

#[test]
fn text_on_fixed_or_in_a_still_scene_is_not_flagged() {
    silent(
        &stage("  hud bottom 2\n", "  text \"PAUSE\" at (7, 16) on fixed\n"),
        "L-TEXT-ON-BG-SCROLLING",
    );
    let still = format!(
        "{GAME}scene Stage {{\n  text \"PAUSE\" at (7, 8) on bg\n  wait 1\n}}\nstart Stage\n"
    );
    silent(&still, "L-TEXT-ON-BG-SCROLLING");
}

// ---- L-SAVE-WITHOUT-HAS ---------------------------------------------------

const SAVING: &str = "game G { target: dmg, edition: 1, sram: 8192 }\nvar best: u8 = 0 saved\n";

fn title(body: &str) -> String {
    format!("{SAVING}scene Title {{\n{body}  wait 1\n}}\nstart Title\n")
}

#[test]
fn a_restore_not_guarded_by_has_save_is_flagged() {
    let src = title("  restore(0)\n");
    let d = one(&src, "L-SAVE-WITHOUT-HAS");
    assert_eq!(
        d.message,
        "restore(0) in scene Title at :4 is not guarded by has_save(0)"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("test has_save(0) first, or check restore's bool result")
    );
}

#[test]
fn a_guarded_or_checked_restore_is_not_flagged() {
    silent(
        &title("  if has_save(0) {\n    restore(0)\n  }\n"),
        "L-SAVE-WITHOUT-HAS",
    );
    silent(
        &title("  guard has_save(0) else {\n    return\n  }\n  restore(0)\n"),
        "L-SAVE-WITHOUT-HAS",
    );
    silent(
        &title("  if restore(0) {\n    best += 1\n  }\n"),
        "L-SAVE-WITHOUT-HAS",
    );
}

// ---- L-SHARED-CURSOR ------------------------------------------------------

#[test]
fn two_menus_assigned_to_one_field_share_a_cursor() {
    let src = format!(
        "{GAME}scene Battle {{\n  choice: Choice\n  choice = await menu [\"FIGHT\", \"RUN\"] at (1, 13)\n  choice = await menu [\"SLIME\", \"BAT\"] at (1, 13)\n  text \"{{choice}}\" at (1, 1)\n  wait 1\n}}\nstart Battle\n"
    );
    let d = one(&src, "L-SHARED-CURSOR");
    assert_eq!(
        d.message,
        "menu results at :4 and :5 are both assigned to field choice"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("give each menu its own field (pick_action, pick_target)")
    );
    let own = src
        .replace(
            "  choice: Choice\n",
            "  pick_action: Choice\n  pick_target: Choice\n",
        )
        .replacen("choice = await", "pick_action = await", 1)
        .replacen("choice = await", "pick_target = await", 1)
        .replace("{choice}", "{pick_action}{pick_target}");
    silent(&own, "L-SHARED-CURSOR");
}

// ---- L-DIVIDE-IN-LOOP -----------------------------------------------------

fn counter(handler: &str) -> String {
    format!(
        "{GAME}actor Meter 8x8 {{\n  score: u16 = 0\n  rate: u16 = 1\n  shown: u16 = 0\n  {handler} {{\n    shown = score / rate\n    rate = shown + 1\n  }}\n}}\nscene S {{\n  spawn Meter()\n  wait 1\n}}\nstart S\n"
    )
}

#[test]
fn a_division_by_a_variable_every_frame_is_flagged() {
    let d = one(&counter("every frame"), "L-DIVIDE-IN-LOOP");
    assert_eq!(
        d.message,
        "score / rate in every frame at :7 divides by a non-constant, a software loop on the SM83, every tick"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "divide by a constant power of two, which an unsigned value does by shifting, or compute it only when rate changes"
        )
    );
}

#[test]
fn a_division_by_a_constant_or_outside_every_frame_is_not_flagged() {
    silent(
        &counter("every frame").replace("score / rate", "score / 4"),
        "L-DIVIDE-IN-LOOP",
    );
    silent(
        &counter("every frame")
            .replace("score / rate", "score % rate")
            .replace("shown = score % rate", "shown = score / 8"),
        "L-DIVIDE-IN-LOOP",
    );
    silent(&counter("on press a"), "L-DIVIDE-IN-LOOP");
}

#[test]
fn a_remainder_by_a_variable_every_frame_is_flagged_too() {
    let src = counter("every frame").replace("score / rate", "score % rate");
    assert!(
        one(&src, "L-DIVIDE-IN-LOOP")
            .message
            .starts_with("score % rate in every frame")
    );
}

/// A `proc` that divides by a variable inside a loop of `rounds` rounds.
fn spinner(loop_head: &str, body: &str) -> String {
    format!(
        "{GAME}var n: u8 = 77\nvar d: u8 = 3\nvar q: u8 = 0\nproc go() {{\n  var i: u8 = 0\n  {loop_head} {{\n{body}    i += 1\n  }}\n}}\nscene S {{\n  go()\n  loop {{ wait 1 }}\n}}\nstart S\n"
    )
}

#[test]
fn a_division_by_a_variable_in_a_procs_loop_is_flagged_each_round() {
    let src = spinner("while i < 64 max 64", "    q = n / d\n");
    let d = one(&src, "L-DIVIDE-IN-LOOP");
    assert_eq!(
        d.message,
        "n / d in a loop at :8 divides by a non-constant, a software loop on the SM83, every round"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "divide by a constant power of two, which an unsigned value does by shifting, or compute it only when d changes"
        )
    );
    assert_eq!(d.item.as_deref(), Some("proc go"));
    let rem = spinner("repeat 64", "    q = n % d\n");
    assert!(
        one(&rem, "L-DIVIDE-IN-LOOP")
            .message
            .starts_with("n % d in a loop at :")
    );
    let each = spinner("for k in 0..64", "    q = n / d\n");
    one(&each, "L-DIVIDE-IN-LOOP");
}

#[test]
fn a_division_in_a_procs_loop_is_flagged_once_however_deep_the_loops_nest() {
    let src = spinner(
        "while i < 8 max 8",
        "    for k in 0..8 {\n      q = n / d\n    }\n",
    );
    one(&src, "L-DIVIDE-IN-LOOP");
}

#[test]
fn a_division_by_a_constant_or_outside_a_loop_in_a_proc_is_not_flagged() {
    silent(
        &spinner("while i < 64 max 64", "    q = n / 4\n"),
        "L-DIVIDE-IN-LOOP",
    );
    let once = format!(
        "{GAME}var n: u8 = 77\nvar d: u8 = 3\nvar q: u8 = 0\nproc go() {{\n  q = n / d\n}}\nscene S {{\n  go()\n  loop {{ wait 1 }}\n}}\nstart S\n"
    );
    silent(&once, "L-DIVIDE-IN-LOOP");
}

#[test]
fn a_division_in_a_scripts_loop_that_waits_each_round_is_not_flagged() {
    let src = format!(
        "{GAME}var n: u8 = 77\nvar d: u8 = 3\nvar q: u8 = 0\nscene S {{\n  loop {{\n    q = n / d\n    wait 1\n  }}\n}}\nstart S\n"
    );
    silent(&src, "L-DIVIDE-IN-LOOP");
}

#[test]
fn a_division_in_a_scripts_loop_that_does_not_wait_is_flagged() {
    let src = format!(
        "{GAME}var n: u8 = 77\nvar d: u8 = 3\nvar q: u8 = 0\nscene S {{\n  var i: u8 = 0\n  while i < 16 max 16 {{\n    q = n / d\n    i += 1\n  }}\n  loop {{ wait 1 }}\n}}\nstart S\n"
    );
    one(&src, "L-DIVIDE-IN-LOOP");
}

// ---- L-HARDCODED-MAP ------------------------------------------------------

const LEVELS: &str = "tiles cells (empty, wall)\nmap level1 cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\n";
const LEVEL2: &str = "map level2 cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n#.\n\"\"\"\nscene Room2 {\n  map level2\n  spawn Walker()\n  wait 1\n}\n";

fn walker(arg: &str) -> String {
    format!(
        "{GAME}{LEVELS}actor Walker 8x8 {{\n  every frame {{\n    if tile_at({arg}, 0, 0) == cells.wall {{\n      pos.x += 1\n    }}\n  }}\n}}\nscene Room {{\n  map level1\n  spawn Walker()\n  wait 1\n}}\nstart Room\n{LEVEL2}"
    )
}

#[test]
fn an_actor_passing_a_named_map_is_flagged() {
    let d = one(&walker("level1"), "L-HARDCODED-MAP");
    assert_eq!(
        d.message,
        "actor Walker passes map level1 at :8, where its scene's current map is meant"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("take the map as a parameter, and pass map from the scene")
    );
}

/// Room2 shows another map and never holds a Walker.
fn walker_in_room_only(arg: &str) -> String {
    walker(arg).replace("  map level2\n  spawn Walker()\n", "  map level2\n")
}

#[test]
fn a_map_every_scene_holding_the_actor_shows_is_its_current_one() {
    silent(&walker("level1").replace(LEVEL2, ""), "L-HARDCODED-MAP");
    silent(&walker_in_room_only("level1"), "L-HARDCODED-MAP");
}

/// A scene's own code knows its map, so it is not judged even where
/// another scene shows another map (an actor naming `level1` there is
/// flagged: `an_actor_passing_a_named_map_is_flagged`). The remedy's own
/// form is rv202_probes.rs ▸ `the_hardcoded_map_remedy_form_checks_and_is_silent`.
#[test]
fn a_scene_naming_its_own_map_is_not_flagged() {
    let scene = format!(
        "{GAME}{LEVELS}scene Room {{\n  map level1\n  if tile_at(level1, 0, 0) == cells.wall {{\n    wait 2\n  }}\n  wait 1\n}}\nstart Room\nmap level2 cell 8 ram legend {{ '.': empty, '#': wall }} \"\"\"\n#.\n\"\"\"\nscene Room2 {{\n  map level2\n  wait 1\n}}\n"
    );
    silent(&scene, "L-HARDCODED-MAP");
}

// ---- L-WORD-WIDER-THAN-BOX ------------------------------------------------

#[test]
fn a_word_wider_than_the_box_is_flagged() {
    let src = format!(
        "{GAME}scene S {{\n  await say \"Welcome to Llanfairpwllgwyngyll\"\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&src, "L-WORD-WIDER-THAN-BOX");
    assert_eq!(
        d.message,
        "say at :3: the word Llanfairpwllgwyngyll is 160 px wide and the box 144; it breaks after the last glyph that fits"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("shorten the word, or add a hyphen where it may break")
    );
    silent(
        &src.replace("Llanfairpwllgwyngyll", "Llanfair-pwllgwyngyll"),
        "L-WORD-WIDER-THAN-BOX",
    );
}
