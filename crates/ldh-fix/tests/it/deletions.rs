//! The fixes that delete code that cannot run or does nothing (rulings ▸
//! Hundred-twenty-first round 2; 08 ▸ `ldh fix`): `wait 0`, a `speed` on
//! a fixed font, an `if` whose whole condition D-NEVER-NONE knows, an
//! identical second setting line, and W-UNREACHABLE's statements. Each is
//! run through `ldh fix`, and the fixed game checks clean.

use ldh_diag::Code;

use crate::support::{fixed_clean, fixes_of};

#[test]
fn deletes_a_wait_0_line() {
    let src = "scene Play {\n  wait 0\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::WaitZero, src);
    assert_eq!(fixed, "scene Play {\n  wait 1\n}\n");
}

#[test]
fn deletes_a_wait_of_a_constant_folded_to_0() {
    let src = "let Z = 0\ntask t() {\n  wait Z\n  wait 1\n}\nscene Play { await t() }\n";
    let fixed = fixed_clean(Code::WaitZero, src);
    assert_eq!(
        fixed,
        "let Z = 0\ntask t() {\n  wait 1\n}\nscene Play { await t() }\n"
    );
}

#[test]
fn deletes_a_wait_0_sharing_its_line_but_not_the_line() {
    let src = "scene Play {\n  race { wait 0 } with { wait 1 }\n  wait 1\n}\n";
    assert_eq!(fixes_of(Code::WaitZero, src), 1);
    let fixed = fixed_clean(Code::WaitZero, src);
    assert_eq!(
        fixed,
        "scene Play {\n  race { } with { wait 1 }\n  wait 1\n}\n"
    );
}

#[test]
fn leaves_every_0_to_the_author() {
    let src = "actor A 8x8 {\n  every 0 { }\n  loop { yield }\n}\nscene Play { wait 1 }\n";
    assert_eq!(fixes_of(Code::WaitZero, src), 0);
}

#[test]
fn deletes_the_speed_of_text_in_a_fixed_font() {
    let src = "scene Play {\n  text \"PAUSE\" at (7, 8) speed 2\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::SpeedFixedFont, src);
    assert_eq!(
        fixed,
        "scene Play {\n  text \"PAUSE\" at (7, 8)\n  wait 1\n}\n"
    );
}

#[test]
fn deletes_speed_max_on_a_fixed_font_too() {
    let src = "scene Play {\n  text \"PAUSE\" at (7, 8) speed max\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::SpeedFixedFont, src);
    assert_eq!(
        fixed,
        "scene Play {\n  text \"PAUSE\" at (7, 8)\n  wait 1\n}\n"
    );
}

#[test]
fn deletes_an_identical_second_voices_line() {
    let src = "scene Stage {\n  voices pulse1, wave\n  voices pulse1, wave\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::SettingTwice, src);
    assert_eq!(fixed, "scene Stage {\n  voices pulse1, wave\n  wait 1\n}\n");
}

#[test]
fn deletes_an_identical_second_sprites_cycle_line() {
    let src = "scene Play {\n  sprites cycle\n  sprites cycle\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::SettingTwice, src);
    assert_eq!(fixed, "scene Play {\n  sprites cycle\n  wait 1\n}\n");
}

#[test]
fn unwraps_an_if_on_a_name_already_unwrapped() {
    let src = format!(
        "{BALL}proc push(b: Ball?) {{\n  if let b {{\n    if b != none {{ b.vx = 1 }}\n  }}\n}}\n"
    );
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!("{BALL}proc push(b: Ball?) {{\n  if let b {{\n    b.vx = 1\n  }}\n}}\n")
    );
}

#[test]
fn leaves_a_different_second_voices_line_to_the_author() {
    let src = "scene Stage {\n  voices pulse1\n  voices wave\n  wait 1\n}\n";
    assert_eq!(fixes_of(Code::SettingTwice, src), 0);
}

#[test]
fn deletes_the_statements_after_a_goto() {
    let src = "scene Play {\n  wait 1\n  goto Play\n  wait 2\n  wait 3\n}\n";
    let fixed = fixed_clean(Code::Unreachable, src);
    assert_eq!(fixed, "scene Play {\n  wait 1\n  goto Play\n}\n");
}

#[test]
fn deletes_the_statements_after_a_return_in_a_proc() {
    let src = "var hp: u8 = 0\nproc hurt() {\n  hp = 1\n  return\n  hp = 2\n}\nscene Play {\n  hurt()\n  wait 1\n}\n";
    let fixed = fixed_clean(Code::Unreachable, src);
    assert_eq!(
        fixed,
        "var hp: u8 = 0\nproc hurt() {\n  hp = 1\n  return\n}\nscene Play {\n  hurt()\n  wait 1\n}\n"
    );
}

#[test]
fn deletes_the_else_of_a_spawn_into_a_recycle_pool() {
    let src = "\
var lost: u8 = 0
actor Spark 8x8 {
  loop { yield }
}
pool sparks: Spark[2] recycle
scene Play {
  spawn Spark() in sparks else { lost += 1 }
  wait 1
}
";
    let fixed = fixed_clean(Code::Unreachable, src);
    assert_eq!(fixed, src.replace(" else { lost += 1 }", ""));
}

const BALL: &str = "actor Ball 8x8 { vx: i8 = 0 }\n";

#[test]
fn unwraps_an_if_whose_whole_condition_is_always_true() {
    let src = format!("{BALL}proc push(b: Ball) {{\n  if b != none {{ b.vx = 1 }}\n}}\n");
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!("{BALL}proc push(b: Ball) {{\n  b.vx = 1\n}}\n")
    );
}

#[test]
fn unwraps_it_with_the_chain_fix_inside_as_help_shows() {
    let src = format!("{BALL}proc push(b: Ball) {{\n  if b != none {{ b?.vx = 1 }}\n}}\n");
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!("{BALL}proc push(b: Ball) {{\n  b.vx = 1\n}}\n")
    );
}

#[test]
fn unwraps_a_block_over_lines_and_drops_its_else() {
    let src = format!(
        "{BALL}proc push(b: Ball) {{\n  if b != none {{\n    b.vx = 1\n    if b.vx > 0 {{\n      b.vx = 2\n    }}\n  }} else {{\n    b.vx = 3\n  }}\n}}\n"
    );
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!(
            "{BALL}proc push(b: Ball) {{\n  b.vx = 1\n  if b.vx > 0 {{\n    b.vx = 2\n  }}\n}}\n"
        )
    );
}

#[test]
fn deletes_an_if_whose_whole_condition_is_always_false() {
    let src = format!(
        "{BALL}var lost: u8 = 0\nproc push(b: Ball) {{\n  if b == none {{\n    lost += 1\n  }}\n  b.vx = 1\n}}\n"
    );
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!("{BALL}var lost: u8 = 0\nproc push(b: Ball) {{\n  b.vx = 1\n}}\n")
    );
}

#[test]
fn keeps_only_the_else_of_an_if_always_false() {
    let src = format!(
        "{BALL}var lost: u8 = 0\nproc push(b: Ball) {{\n  if b == none {{\n    lost += 1\n  }} else {{\n    b.vx = 1\n  }}\n}}\n"
    );
    let fixed = fixed_clean(Code::NeverNone, &src);
    assert_eq!(
        fixed,
        format!("{BALL}var lost: u8 = 0\nproc push(b: Ball) {{\n  b.vx = 1\n}}\n")
    );
}

#[test]
fn leaves_an_if_whose_block_declares_a_name() {
    // Unwrapped, `let n` would join the enclosing block's names.
    let src = format!(
        "{BALL}proc push(b: Ball) {{\n  if b != none {{\n    let n: i8 = 1\n    b.vx = n\n  }}\n}}\n"
    );
    assert_eq!(fixes_of(Code::NeverNone, &src), 0);
}

#[test]
fn leaves_a_test_that_is_part_of_a_condition() {
    let src = format!(
        "{BALL}var go: bool = true\nproc push(b: Ball) {{\n  if go && b != none {{ b.vx = 1 }}\n}}\n"
    );
    assert_eq!(fixes_of(Code::NeverNone, &src), 0);
}
