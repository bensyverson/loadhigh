//! Leaf nKrsTG's criterion for Sokoban: examples/sokoban/sokoban.ldh, lowered by
//! ldh-lower (std.grid's bodies compiled as its own routines and inline
//! tasks) and emitted by ldh-gb, builds through gbcli, and the built ROM
//! agrees with the interpreter at every tick boundary under the key
//! scripts of the program's own `test` blocks (S1 to S6), each written as
//! the input the test's statements give: a `press b` holds `b` for one
//! tick, `set` is a poke before the tick's phase 1. `ldh test --on rom`
//! is not built, so the tests' `expect`s are not run on the ROM; the
//! compare reads every traced field instead, the tests' among them.

use crate::rv114_probes::must_agree;
use crate::support::repo;

fn sokoban() -> String {
    std::fs::read_to_string(repo().join("examples/sokoban/sokoban.ldh"))
        .expect("examples/sokoban/sokoban.ldh")
}

fn agree(name: &str, input: &str) {
    must_agree(name, &sokoban(), input);
}

/// S1: level 1, Right: the crate reaches its target, CLEAR shows for its
/// 90 ticks, and level 2 starts.
#[test]
#[ignore = "pre-release: 130 ticks of gbcli requests; sok_*.rs keep Sokoban's forms warm"]
fn prerelease_sokoban_s1_agrees_with_the_built_rom() {
    agree(
        "sok-s1",
        r#"{"ticks": 130, "keys": [[2, ["right"]], [3, []]], "pokes": []}"#,
    );
}

/// S2: level 2, Right held 30 ticks: one cell at most.
#[test]
#[ignore = "pre-release: gbcli requests a tick"]
fn prerelease_sokoban_s2_agrees_with_the_built_rom() {
    agree(
        "sok-s2",
        r#"{"ticks": 50, "keys": [[1, ["select"]], [2, []], [5, ["right"]], [35, []]], "pokes": [[1, [["vars.level_no", 1]]]]}"#,
    );
}

/// S3: level 2, Down into a crate with a crate behind it: nothing moves,
/// no move counted.
#[test]
#[ignore = "pre-release: gbcli requests a tick"]
fn prerelease_sokoban_s3_agrees_with_the_built_rom() {
    agree(
        "sok-s3",
        r#"{"ticks": 30, "keys": [[1, ["select"]], [2, []], [5, ["down"]], [6, []]], "pokes": [[1, [["vars.level_no", 1]]]]}"#,
    );
}

/// S4: level 2, four moves (the last a push), then four presses of B
/// undo them all.
#[test]
#[ignore = "pre-release: gbcli requests a tick"]
fn prerelease_sokoban_s4_agrees_with_the_built_rom() {
    agree(
        "sok-s4",
        r#"{"ticks": 70, "keys": [[1, ["select"]], [2, []], [5, ["right"]], [6, []], [16, ["down"]], [17, []], [27, ["down"]], [28, []], [38, ["left"]], [39, []], [50, ["b"]], [51, []], [52, ["b"]], [53, []], [54, ["b"]], [55, []], [56, ["b"]], [57, []]], "pokes": [[1, [["vars.level_no", 1]]]]}"#,
    );
}

/// S5: level 2, a move, then Select: the initial state and an empty undo
/// history (B then does nothing).
#[test]
#[ignore = "pre-release: gbcli requests a tick"]
fn prerelease_sokoban_s5_agrees_with_the_built_rom() {
    agree(
        "sok-s5",
        r#"{"ticks": 40, "keys": [[1, ["select"]], [2, []], [5, ["right"]], [6, []], [16, ["select"]], [17, []], [20, ["b"]], [21, []]], "pokes": [[1, [["vars.level_no", 1]]]]}"#,
    );
}

/// S6's path: THE END after the last level's banner, then Start back to
/// level 1. S6 sets each crate's `cell`, a record's leaf, which the
/// interpreter's pokes do not reach (ldh-interp trace.rs ▸ poke takes a
/// scalar or a `v2`'s axis), and level 3 cannot be solved by moves (its
/// targets at (1,1) and (1,3) each need the other free to push a crate
/// into), so this clears level 1 by S1's Right and sets `level_no` to 2
/// during the banner: the scene's `if level_no == 2 { goto TheEnd }` then
/// runs as S6's does.
#[test]
#[ignore = "pre-release: 140 ticks of gbcli requests"]
fn prerelease_sokoban_s6_agrees_with_the_built_rom() {
    agree(
        "sok-s6",
        r#"{"ticks": 140, "keys": [[2, ["right"]], [3, []], [120, ["start"]], [121, []]], "pokes": [[50, [["vars.level_no", 2]]]]}"#,
    );
}

/// Spike S7's Sokoban scenario `run600` on level 3 (S7's retired s7.py ▸
/// SOKO_RUN: shoves, a crate into the wall, free moves, walls and nine
/// undos), as scripts/r7_figures.py's `sokoban` runs it for R7's
/// figures: `level_no` set to 2 and Select at tick 8, S7's keys from tick
/// 16. The figures measure this ROM, so it must agree.
#[test]
#[ignore = "pre-release: 616 ticks of gbcli requests"]
fn prerelease_sokoban_run600_agrees_with_the_built_rom() {
    agree(
        "sok-run600",
        r#"{"ticks": 616, "keys": [[8, ["select"]], [9, []], [26, ["up"]], [28, []], [46, ["up"]], [48, []], [66, ["up"]], [68, []], [86, ["left"]], [88, []], [106, ["left"]], [108, []], [126, ["left"]], [128, []], [146, ["down"]], [148, []], [166, ["b"]], [168, []], [186, ["b"]], [188, []], [206, ["b"]], [208, []], [226, ["right"]], [228, []], [246, ["down"]], [248, []], [266, ["down"]], [268, []], [286, ["left"]], [288, []], [306, ["left"]], [308, []], [326, ["left"]], [328, []], [346, ["left"]], [348, []], [366, ["up"]], [368, []], [386, ["b"]], [388, []], [406, ["b"]], [408, []], [426, ["b"]], [428, []], [466, ["right"]], [468, []], [486, ["up"]], [488, []], [506, ["up"]], [508, []], [526, ["left"]], [528, []], [546, ["left"]], [548, []], [566, ["down"]], [568, []], [586, ["b"]], [588, []]], "pokes": [[8, [["vars.level_no", 2]]]]}"#,
    );
}
