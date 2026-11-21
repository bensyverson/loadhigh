//! Review rv202's probes of commit a1cfc00e (ldh-lint's static lints).
//! Each red probe is a finding's regression test; the rest pin what held.

use crate::support::{GAME, fixed, lint, lint_with, one, silent, with_code};
use ldh_lint::LintOptions;

// ---- L-TEXT-ON-BG-SCROLLING: a camera another scene's actor moves ---------

/// A title screen that draws on the background and never moves its
/// camera, beside a level whose hero scrolls the camera. Title holds no
/// Hero, so its text never scrolls.
#[test]
#[ignore = "rv202 red probe"]
fn rv202_text_in_a_still_title_is_not_flagged_for_a_level_actors_camera() {
    let src = format!(
        "{GAME}actor Hero 8x8 {{\n  every frame {{\n    camera.x += 1\n  }}\n}}\nscene Title {{\n  text \"PRESS START\" at (5, 8)\n  wait press start\n  goto Level\n}}\nscene Level {{\n  spawn Hero()\n  wait 1\n}}\nstart Title\n"
    );
    silent(&src, "L-TEXT-ON-BG-SCROLLING");
}

// ---- L-UNUSED: a scene field read only by the scene's own `map` setting ---

#[test]
#[ignore = "rv202 red probe"]
fn rv202_a_scene_field_read_by_its_map_setting_is_used() {
    let src = format!(
        "{GAME}tiles ts (a, b)\nmap m1 cell 8 ram legend {{ '.': a }} \"\"\"\n..\n\"\"\"\nmap m2 cell 8 ram legend {{ '.': a }} \"\"\"\n..\n\"\"\"\nlet LEVELS: map[2] = [m1, m2]\nscene S {{\n  stage: u8 = 0\n  map LEVELS[stage]\n  wait 1\n}}\nstart S\n"
    );
    silent(&src, "L-UNUSED");
}

/// An actor field read only by another field's default.
#[test]
#[ignore = "rv202 red probe"]
fn rv202_a_field_read_by_another_fields_default_is_used() {
    let src = format!(
        "{GAME}actor Hero 8x8 {{\n  base: u8 = 3\n  hp: u8 = base\n  every frame {{\n    if hp == 0 {{\n      kill self\n    }}\n  }}\n}}\nscene S {{\n  spawn Hero()\n  wait 1\n}}\nstart S\n"
    );
    let errors: Vec<_> = lint_with(&src, &LintOptions::default())
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    if !errors.is_empty() {
        return; // the language refuses it: nothing to judge
    }
    silent(&src, "L-UNUSED");
}

/// The message of a compound `/=`: 08's `{expr}` is the division.
#[test]
fn rv202_a_compound_division_names_the_operation() {
    let src = format!(
        "{GAME}actor Meter 8x8 {{\n  score: u16 = 100\n  rate: u16 = 1\n  every frame {{\n    score /= rate\n    rate += 1\n  }}\n}}\nscene S {{\n  spawn Meter()\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&src, "L-DIVIDE-IN-LOOP");
    assert_eq!(
        d.message,
        "score /= rate in every frame at :6 divides by a non-constant, a software loop on the SM83, every tick"
    );
}

// ---- L-WORD-WIDER-THAN-BOX: a word wider than two boxes -----------------

/// 40 glyphs force two breaks in one word; 08's row is "once per word",
/// and the second report must not name a fragment of it.
#[test]
#[ignore = "rv202 red probe"]
fn rv202_a_word_two_boxes_wide_is_reported_once_by_its_whole_spelling() {
    let word = "Abcdefghijklmnopqrstuvwxyzabcdefghijklmn"; // 40 glyphs
    let src = format!("{GAME}scene S {{\n  await say \"Hi {word}\"\n  wait 1\n}}\nstart S\n");
    let ds = with_code(&src, "L-WORD-WIDER-THAN-BOX");
    let msgs: Vec<&str> = ds.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(ds.len(), 1, "{msgs:#?}");
    assert!(
        msgs[0].contains(&format!("the word {word} is 320 px")),
        "{msgs:#?}"
    );
}

// ---- L-HARDCODED-MAP: the remedy's own form -----------------------------

const LEVELS: &str = "tiles cells (empty, wall)\nmap level1 cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\nmap level2 cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n#.\n\"\"\"\n";

/// "take the map as a parameter, and pass map from the scene", in the
/// program where the named map is flagged (two scenes, both holding it).
#[test]
fn rv202_the_hardcoded_map_remedy_form_checks_and_is_silent() {
    let src = format!(
        "{GAME}{LEVELS}actor Walker 8x8 {{\n  m: map\n  every frame {{\n    if tile_at(m, 0, 0) == cells.wall {{\n      pos.x += 1\n    }}\n  }}\n}}\nscene Room {{\n  map level1\n  spawn Walker(m: map)\n  wait 1\n}}\nscene Room2 {{\n  map level2\n  spawn Walker(m: map)\n  wait 1\n}}\nstart Room\n"
    );
    silent(&src, "L-HARDCODED-MAP");
    let flagged = src.replace("tile_at(m, 0, 0)", "tile_at(level1, 0, 0)");
    one(&flagged, "L-HARDCODED-MAP");
}

/// `n` uses of a named map in one actor that two scenes showing two maps
/// hold.
fn many_map_uses(n: usize) -> String {
    let uses: String = (0..n)
        .map(|i| {
            format!(
                "    if tile_at(level1, {}, 0) == cells.wall {{\n      pos.x += 1\n    }}\n",
                i % 2
            )
        })
        .collect();
    format!(
        "{GAME}{LEVELS}actor Walker 8x8 {{\n  every frame {{\n{uses}  }}\n}}\nscene Room {{\n  map level1\n  spawn Walker()\n  wait 1\n}}\nscene Room2 {{\n  map level2\n  spawn Walker()\n  wait 1\n}}\nstart Room\n"
    )
}

/// hardcoded_map.rs ▸ `elsewhere` recomputes `scene_spawns` for every
/// scene at every use, so the time grows with uses × program size.
#[test]
#[ignore = "pre-release: a linearity probe, timing-sensitive"]
fn prerelease_timing_rv202_hardcoded_map_is_linear_in_its_uses() {
    let time = |n: usize| {
        let src = many_map_uses(n);
        let t = std::time::Instant::now();
        let found = with_code(&src, "L-HARDCODED-MAP").len();
        assert_eq!(found, n);
        t.elapsed().as_secs_f64()
    };
    let small = time(500);
    let large = time(2000);
    // Linear is about 4 times; quadratic about 16.
    assert!(
        large < 8.0 * small,
        "500 uses {small:.2}s, 2000 uses {large:.2}s"
    );
}

// ---- L-NONE-TEST: the guard fix and a later reassignment ------------------

/// `if t == none { return }` then `t = none` later in the same block: the
/// guard's fix makes `t` a `let` for the rest of the block, so the later
/// write is refused. 08: the fix is withheld where the block reassigns.
#[test]
#[ignore = "rv202 red probe"]
fn rv202_the_guard_fix_is_withheld_when_the_rest_of_the_block_reassigns() {
    let src = format!(
        "{GAME}actor Hero 8x8 {{}}\nproc f(h: Hero?) {{\n  var t: Hero? = h\n  if t == none {{\n    return\n  }}\n  t = none\n  if t == none {{\n    return\n  }}\n}}\nscene S {{\n  f(none)\n  wait 1\n}}\nstart S\n"
    );
    for d in with_code(&src, "L-NONE-TEST") {
        if d.primary.line == 5 && !d.fixes.is_empty() {
            let after = fixed(&src, &d);
            let errors: Vec<String> = lint_with(&after, &LintOptions::default())
                .into_iter()
                .filter(|e| e.severity == ldh_diag::Severity::Error)
                .map(|e| format!("{}: {}", e.code.name(), e.message))
                .collect();
            panic!("a fix offered, and the fixed program draws {errors:#?}\n{after}");
        }
    }
}

// ---- L-UNUSED: a local `let` whose initializer has an effect -------------

/// `let hit = step(&v)` (round3-respawn.ldh:31): "delete it" drops the
/// call's write. Pins what the remedy says today.
#[test]
fn rv202_an_unread_let_of_a_proc_call_says_delete_it() {
    let src = format!(
        "{GAME}proc step(inout v: u8) -> bool {{\n  v += 1\n  return true\n}}\nscene S {{\n  var n: u8 = 0\n  let hit = step(&n)\n  text \"{{n}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&src, "L-UNUSED");
    assert_eq!(d.remedy.as_deref(), Some("delete it, or use it"));
    // The call alone, the effect kept: does the language take it?
    let bare = src.replace("  let hit = step(&n)\n", "  step(&n)\n");
    let errors: Vec<_> = lint_with(&bare, &LintOptions::default())
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the call alone is refused: {errors:#?}");
}

// ---- L-UNUSED: names used only in a std-qualified call or template --------

#[test]
fn rv202_a_top_level_constant_used_only_in_a_template_hole_is_used() {
    let src = format!(
        "{GAME}let SPEED = 3\nscene S {{\n  text \"{{SPEED}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    );
    silent(&src, "L-UNUSED");
    let typed = src.replace("let SPEED = 3", "let SPEED: u8 = 3");
    silent(&typed, "L-UNUSED");
}

// ---- Nothing in a std module is credited to the program -----------------

#[test]
fn rv202_a_program_using_std_platformer_draws_no_lint_inside_std() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spikes/s4/platformer.ldh"
    ))
    .unwrap();
    for d in lint(&src) {
        let line = src.lines().nth(d.primary.line as usize - 1).unwrap_or("");
        assert!(
            !line.trim().is_empty(),
            "a lint on a blank line, std's span read as the program's: {d:#?}"
        );
    }
}

/// `if t != none { t?.hp = 1 }`: the `if let` fix leaves a `?.` on a name
/// that can no longer be none. Is the fixed program still accepted?
#[test]
#[ignore = "rv202 red probe"]
fn rv202_the_if_let_fix_keeps_a_chain_through_the_name_accepted() {
    let src = format!(
        "{GAME}actor Hero 8x8 {{\n  hp: u8 = 3\n  every frame {{\n    if hp == 0 {{\n      kill self\n    }}\n  }}\n}}\nproc f(t: Hero?) {{\n  if t != none {{\n    t?.hp = 1\n  }}\n}}\nscene S {{\n  f(none)\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&src, "L-NONE-TEST");
    if d.fixes.is_empty() {
        return;
    }
    let after = fixed(&src, &d);
    let errors: Vec<String> = lint_with(&after, &LintOptions::default())
        .into_iter()
        .filter(|e| e.severity == ldh_diag::Severity::Error)
        .map(|e| format!("{}: {}", e.code.name(), e.message))
        .collect();
    assert!(
        errors.is_empty(),
        "the fix breaks the program: {errors:#?}\n{after}"
    );
}
