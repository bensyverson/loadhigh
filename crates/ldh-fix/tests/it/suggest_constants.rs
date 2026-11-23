//! The suggestions of the diagnostics audit ▸ Part 1 §4, Constants,
//! initialization, ROM data and tests: each is left by plain `ldh fix`,
//! applied by `--all`, and the game then checks without its code (or with
//! the code the audit says comes next).

use ldh_diag::Code;

use crate::support::{suggested, suggested_then};

#[test]
fn a_let_reading_a_var_becomes_a_var_of_its_type() {
    let src = "var bend: u8 = 2\nlet SWAY = bend + 1\nscene Main { bend = SWAY }\n";
    assert_eq!(
        suggested(Code::LetNotConstant, src),
        "var bend: u8 = 2\nvar SWAY: u8 = bend + 1\nscene Main { bend = SWAY }\n"
    );
}

#[test]
fn a_typed_let_keeps_its_type() {
    let src = "var bend: u8 = 2\nlet SWAY: u16 = bend\nscene Main { bend = 1 }\n";
    assert_eq!(
        suggested(Code::LetNotConstant, src),
        "var bend: u8 = 2\nvar SWAY: u16 = bend\nscene Main { bend = 1 }\n"
    );
}

#[test]
fn a_let_reading_such_a_let_is_refused_next() {
    // The audit: the new var is run-time state, so re-check refuses the
    // let that reads it, with that let's own suggestion.
    let src = "var bend: u8 = 2\nlet N = bend\nlet M = N + 1\nscene Main { bend = M }\n";
    assert_eq!(
        suggested_then(Code::LetNotConstant, src, Some(Code::LetNotConstant)),
        "var bend: u8 = 2\nvar N: u8 = bend\nlet M = N + 1\nscene Main { bend = M }\n"
    );
}

const PLAY: &str = "scene Play {\n  combo = 0\n  loop {\n    if held.a {\n      combo += 1\n    }\n    text \"{combo}\" at (1, 1)\n    wait 1\n  }\n}\n";

#[test]
fn a_var_reset_at_a_scenes_start_moves_into_the_scene() {
    let src =
        format!("game G {{ target: dmg, edition: 1 }}\nvar combo: u8 = 0\n{PLAY}start Play\n");
    let moved = PLAY.replacen("scene Play {\n", "scene Play {\n  combo: u8 = 0\n", 1);
    assert_eq!(
        suggested(Code::VarResetInScene, &src),
        format!("game G {{ target: dmg, edition: 1 }}\n{moved}start Play\n")
    );
}

#[test]
fn a_var_read_before_it_starts_is_declared_above_its_reader() {
    let src = "var x: u8 = later + 1\nvar later: u8 = 2\nscene Main {\n  x = later\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::VarNotStarted, src),
        "var later: u8 = 2\nvar x: u8 = later + 1\nscene Main {\n  x = later\n  wait 1\n}\n"
    );
}

#[test]
fn a_var_reading_itself_takes_no_move() {
    let src = "var x: u8 = x + 1\nscene Main {\n  x = 1\n  wait 1\n}\n";
    assert_eq!(crate::support::suggestions_of(Code::VarNotStarted, src), 0);
}

#[test]
fn a_var_whose_initializer_reads_one_between_takes_no_move() {
    // Moved above x, later would read mid before mid starts.
    let src = "var x: u8 = later + 1\nvar mid: u8 = 1\nvar later: u8 = mid\nscene Main {\n  x = later\n  wait 1\n}\n";
    assert_eq!(crate::support::suggestions_of(Code::VarNotStarted, src), 0);
}
