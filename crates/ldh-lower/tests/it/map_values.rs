//! Question 725 (b), ruled 2026-11-15 (rulings ▸ Ninety-sixth round 4):
//! a `props_at` or `tile_at` through a map value in a `proc` or `fn` is
//! refused only where the value can name a `ram` map not shown in a scene
//! the code runs in, by the maps its callers pass in each scene they run
//! in (patterns.md Errata 62). rv129_probes.rs holds the two levels that
//! now lower; these are the cases still refused.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"
##
##
\"\"\"
map lw cell 8 ram legend { '.': empty, '#': wall } \"\"\"
..
..
\"\"\"
var seen: bool = false
proc peek(m: map, x: i16) {
  seen = props_at(m, x, 0).solid
}
";

fn refused(body: &str, why: &str) {
    match lower_text("p", &format!("{HEAD}{body}")) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        Err(e) => panic!("not refused by name: {e}"),
        Ok(_) => panic!("lowered, not refused for {why}"),
    }
}

fn lowers(body: &str) {
    if let Err(e) = lower_text("p", &format!("{HEAD}{body}")) {
        panic!("refused: {e}");
    }
}

/// `Level` passes `lw`, which `Away` shows and `Level` does not: the proc
/// would read `Away`'s shadow from `Level`'s memory.
#[test]
fn a_map_value_naming_a_map_its_scene_does_not_show_is_refused() {
    refused(
        "scene Level {\n  map lv\n  peek(lw, 1)\n  wait 3\n  goto Away\n}\nscene Away {\n  map lw\n  loop {\n    peek(lw, 1)\n    yield\n  }\n}\nstart Level\n",
        "a `props_at` of `ram` map `lw` (through a map value that can name it) from code that can run in scene `Level`",
    );
}

/// The same passed on through a second proc's parameter.
#[test]
fn a_map_value_passed_on_through_a_parameter_is_followed() {
    refused(
        "proc look(m: map) {\n  peek(m, 0)\n}\nscene Level {\n  map lv\n  look(lw)\n  wait 3\n  goto Away\n}\nscene Away {\n  map lw\n  loop {\n    look(lw)\n    yield\n  }\n}\nstart Level\n",
        "`ram` map `lw` (through a map value that can name it) from code that can run in scene `Level`",
    );
}

#[test]
fn a_map_value_passed_on_with_each_scenes_own_map_lowers() {
    lowers(
        "proc look(m: map) {\n  peek(m, 0)\n}\nscene Level {\n  map lv\n  look(lv)\n  wait 3\n  goto Away\n}\nscene Away {\n  map lw\n  loop {\n    look(lw)\n    yield\n  }\n}\nstart Level\n",
    );
}

/// A map held in a `var` can name any shown `ram` map of its tileset, as
/// before.
#[test]
fn a_map_value_from_a_var_still_counts_every_shown_map() {
    refused(
        "var cur: map = lv\nscene Level {\n  map lv\n  peek(cur, 1)\n  wait 3\n  goto Away\n}\nscene Away {\n  map lw\n  loop {\n    peek(lw, 1)\n    yield\n  }\n}\nstart Level\n",
        "from code that can run in scene `Level`",
    );
}

/// The running scene's `map` names the map each scene shows.
#[test]
fn the_running_scenes_map_passed_from_two_levels_lowers() {
    lowers(
        "scene Level {\n  map lv\n  peek(map, 1)\n  wait 3\n  goto Away\n}\nscene Away {\n  map lw\n  loop {\n    peek(map, 1)\n    yield\n  }\n}\nstart Level\n",
    );
}
