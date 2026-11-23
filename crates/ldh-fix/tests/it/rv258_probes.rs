//! Review rv258's probes of the diagnostics audit's suggestions (commit
//! 4af26ccf): layouts the insertion helpers do not expect, and several
//! suggestions applied together by `ldh fix --all`. Red probes are
//! ignored with the finding they show; green ones pin what was found
//! sound.

use ldh_diag::Code;

use crate::support::{after, all, fix_one, suggested, suggestions_of, vars};

/// The one-file game `text` after `ldh fix --all`.
fn fixed_all(text: &str) -> String {
    after(&fix_one(text, &all()), "a.ldh").to_owned()
}

/// F1's game: `visits` shares `combo`'s line and counts Play's runs, which
/// `seen` keeps.
const VISITS: &str = "game G { target: dmg, edition: 1 }\nvar combo: u8 = 0; var visits: u8 = 0\nvar seen: u8 = 0\nscene Play {\n  combo = 0\n  visits += 1\n  seen = visits\n  if visits < 3 {\n    goto Play\n  }\n  loop {\n    combo += 1\n    text \"{combo}\" at (1, 1)\n    wait 1\n  }\n}\nstart Play\n";

#[test]
fn rv258_f1_a_var_sharing_its_line_is_not_moved_into_the_scene() {
    // 08's row: "fixable when the var is declared alone on its line". The
    // suggestion moves the whole line, so `var visits` becomes a local of
    // Play, reset at each run: seen reads 1 where it read 3.
    assert_eq!(vars(VISITS, 10).unwrap()["seen"], 3);
    assert_eq!(suggestions_of(Code::VarResetInScene, VISITS), 0);
    let fixed = fixed_all(VISITS);
    assert_eq!(
        vars(&fixed, 10).unwrap()["seen"],
        3,
        "after --all:\n{fixed}"
    );
}

/// F2's game: `x` is read after a comment holding `}`, and a global `x`
/// stands outside.
const SHADOW: &str = "var n: u8 = 0\nvar x: u8 = 7\nproc bump() { n += 1 }\nscene Main {\n  let x = bump() // }\n  n = x\n}\n";

#[test]
fn rv258_f2_a_read_binding_is_kept_past_a_brace_in_a_comment() {
    // unread_let (moved_values.rs) finds the block's end by counting
    // braces, comments and strings included, so it misses the read and
    // deletes `let x = `; `n = x` then reads the global, and checks.
    assert_eq!(suggestions_of(Code::NoResult, SHADOW), 0);
    let fixed = fixed_all(SHADOW);
    assert!(fixed.contains("let x = bump()"), "after --all:\n{fixed}");
}

#[test]
fn rv258_f2_a_read_binding_is_kept_past_an_escaped_brace_in_a_string() {
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x = bump()\n  text \"\\}\" at (1, 1)\n  n = x\n}\n";
    assert_eq!(suggestions_of(Code::NoResult, src), 0);
}

#[test]
fn rv258_f3_two_missing_protocol_fields_are_both_declared_in_one_run() {
    // Both suggestions insert at the same byte, which apply::conflict
    // counts as an overlap, so one --all run declares one field.
    let src = "record Cell { x: u8, y: u8 }\nprotocol Pushable { cell: Cell, hp: u8 }\nactor Crate: Pushable 8x8 {\n  wait 1\n}\nscene Main { spawn Crate() }\n";
    assert_eq!(suggestions_of(Code::ProtocolFieldMissing, src), 2);
    let fixed = fixed_all(src);
    assert!(
        fixed.contains("\n  cell: Cell\n") && fixed.contains("\n  hp: u8\n"),
        "after --all:\n{fixed}"
    );
}

#[test]
fn rv258_f3_two_vars_reset_in_one_scene_both_move_in_one_run() {
    let src = "game G { target: dmg, edition: 1 }\nvar a: u8 = 0\nvar b: u8 = 0\nscene Play {\n  a = 0\n  b = 0\n  loop {\n    a += 1\n    b += 1\n    text \"{a} {b}\" at (1, 1)\n    wait 1\n  }\n}\nstart Play\n";
    let fixed = fixed_all(src);
    assert!(!fixed.contains("var b"), "after --all:\n{fixed}");
}

#[test]
fn rv258_f3_a_refutable_let_in_a_wait_free_one_line_loop_takes_both_edits() {
    // `; yield` and ` else { return }` both insert after `s`.
    let src = "union Shape { circle(r: u8), dot }\nvar s: Shape = Shape.dot\nscene Main {\n  loop { let Shape.circle(r) = s }\n}\n";
    let fixed = fixed_all(src);
    assert!(
        fixed.contains("else { return }") && fixed.contains("yield"),
        "after --all:\n{fixed}"
    );
}

#[test]
fn rv258_f4_a_crlf_file_keeps_its_line_ends() {
    let src = "var n: u8 = 0\r\nscene Main {\r\n  loop {\r\n    n += 1\r\n  }\r\n}\r\n";
    let fixed = suggested(Code::LoopWithoutWait, src);
    assert_eq!(
        fixed,
        "var n: u8 = 0\r\nscene Main {\r\n  loop {\r\n    n += 1\r\n    yield\r\n  }\r\n}\r\n"
    );
}

#[test]
fn rv258_f5_a_field_default_takes_no_alive_wrap() {
    // wrappable_line takes an actor's field line for a statement; the
    // wrap cannot parse, so ldh fix skips what the diagnostic offers.
    let src = "actor Ball 8x8 {\n  hp: u8 = 3\n}\nactor Paddle 8x8 {\n  y: u8 = Ball.hp\n  loop {\n    wait 1\n  }\n}\nscene Main {\n  spawn Paddle()\n  loop {\n    wait 1\n  }\n}\n";
    assert_eq!(suggestions_of(Code::SingleKindUnguarded, src), 0);
}

#[test]
fn rv258_f6_an_empty_actor_takes_its_field_with_a_space_before_the_brace() {
    let src = "protocol Pushable { hp: u8 }\nactor Crate: Pushable 8x8 {}\nscene Main { spawn Crate() }\n";
    assert_eq!(
        suggested(Code::ProtocolFieldMissing, src),
        "protocol Pushable { hp: u8 }\nactor Crate: Pushable 8x8 { hp: u8 }\nscene Main { spawn Crate() }\n"
    );
}

// Green: layouts found sound.

#[test]
fn rv258_a_yield_goes_before_a_comment_after_the_loops_brace() {
    let src = "var n: u8 = 0\nscene Main {\n  loop { n += 1 } // spin\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop { n += 1; yield } // spin\n}\n"
    );
}

#[test]
fn rv258_a_yield_takes_the_bodys_tabs_with_no_final_newline() {
    let src = "var n: u8 = 0\nscene Main {\n\tloop {\n\t\tn += 1\n\t}\n}";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n\tloop {\n\t\tn += 1\n\t\tyield\n\t}\n}"
    );
}

#[test]
fn rv258_a_yield_follows_a_statement_closing_its_block() {
    let src = "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1 }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1; yield }\n}\n"
    );
}

#[test]
fn rv258_a_yield_follows_a_comment_line_and_a_nested_block() {
    let src = "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1\n    // more\n  }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop {\n    n += 1\n    // more\n    yield\n  }\n}\n"
    );
    let src = "var n: u8 = 0\nscene Main {\n  loop { if n > 1 { n = 0 } }\n}\n";
    assert_eq!(
        suggested(Code::LoopWithoutWait, src),
        "var n: u8 = 0\nscene Main {\n  loop { if n > 1 { n = 0 }; yield }\n}\n"
    );
}

#[test]
fn rv258_a_yield_in_a_cut_body_is_left() {
    // The yield would be D-CUT-BODY-WAITS; ldh fix's trial refuses it.
    let src = "var n: u8 = 0\nscene A {\n  cut {\n    loop {\n      n += 1\n    }\n  }\n  goto B\n}\nscene B { }\n";
    let r = fix_one(src, &all());
    assert!(r.applied.is_empty(), "{:?}", r.applied);
}

#[test]
fn rv258_an_else_and_a_loop_on_one_line_take_both_edits() {
    let src = "var n: u8 = 0\nscene Main {\n  loop { guard n > 0 else { n = 1 } }\n}\n";
    assert_eq!(
        fixed_all(src),
        "var n: u8 = 0\nscene Main {\n  loop { guard n > 0 else { n = 1; return }; yield }\n}\n"
    );
}

#[test]
fn rv258_a_return_follows_a_line_ending_in_a_comment() {
    let src =
        "var n: u8 = 0\nscene Main {\n  guard n > 0 else {\n    n = 1 // reset\n  }\n  n = 2\n}\n";
    assert_eq!(
        suggested(Code::ElseMustLeave, src),
        "var n: u8 = 0\nscene Main {\n  guard n > 0 else {\n    n = 1 // reset\n    return\n  }\n  n = 2\n}\n"
    );
}

#[test]
fn rv258_a_break_with_a_comment_goes_with_its_line() {
    let src = "enum Mood { idle, walk }\nvar n: u8 = 0\nproc p(m: Mood) {\n  match m {\n    .idle => {\n      n = 1\n      break // done\n    }\n    .walk => { break }\n  }\n}\nscene Main { p(.idle) }\n";
    assert_eq!(
        fixed_all(src),
        "enum Mood { idle, walk }\nvar n: u8 = 0\nproc p(m: Mood) {\n  match m {\n    .idle => {\n      n = 1\n    }\n    .walk => { }\n  }\n}\nscene Main { p(.idle) }\n"
    );
}

#[test]
fn rv258_a_chained_write_goes_before_a_trailing_comment() {
    let src = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\npool balls: Ball[2]\nscene Main {\n  let b = spawn Ball() in balls\n  b.vx = 2 // go\n  wait 1\n}\n";
    assert!(suggested(Code::OptionalUnchecked, src).contains("  b?.vx = 2 // go\n"));
}

#[test]
fn rv258_a_typed_no_result_let_and_one_in_a_nested_block_are_the_call() {
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x: u8 = bump()\n  if n == 0 {\n    let y = bump()\n  }\n  n = 2\n}\n";
    assert_eq!(
        fixed_all(src),
        "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  bump()\n  if n == 0 {\n    bump()\n  }\n  n = 2\n}\n"
    );
}

#[test]
fn rv258_inout_reaches_a_later_parameter_and_a_let_argument_is_refused() {
    let src = "var a: u8 = 0\nvar b: u8 = 0\nproc bump(k: u8, c: u8) {\n  c += k\n}\nscene Main {\n  bump(1, a)\n  bump(2, b)\n}\n";
    assert_eq!(
        suggested(Code::ParamReadonly, src),
        "var a: u8 = 0\nvar b: u8 = 0\nproc bump(k: u8, inout c: u8) {\n  c += k\n}\nscene Main {\n  bump(1, &a)\n  bump(2, &b)\n}\n"
    );
    // `&k` on a let: offered, and ldh fix's trial refuses it.
    let src = "record Cell { n: u8 }\nvar a: Cell = Cell(n: 0)\nproc bump(c: Cell) {\n  c.n = 1\n}\nscene Main {\n  let k = Cell(n: 3)\n  bump(a)\n  bump(k)\n}\n";
    assert_eq!(fixed_all(src), src);
}

#[test]
fn rv258_a_one_line_scene_takes_its_moved_field_first() {
    let src = "game G { target: dmg, edition: 1 }\nvar combo: u8 = 0\nscene Play { combo = 0; loop { combo += 1; text \"{combo}\" at (1, 1); wait 1 } }\nstart Play\n";
    assert_eq!(
        suggested(Code::VarResetInScene, src),
        "game G { target: dmg, edition: 1 }\nscene Play { combo: u8 = 0; combo = 0; loop { combo += 1; text \"{combo}\" at (1, 1); wait 1 } }\nstart Play\n"
    );
}

#[test]
fn rv258_f6_a_brace_line_ending_in_a_comment_takes_the_field_on_the_next_line() {
    let src = "protocol Pushable { hp: u8 }\nactor Crate: Pushable 8x8 { // a crate\n  wait 1\n}\nscene Main { spawn Crate() }\n";
    assert_eq!(
        suggested(Code::ProtocolFieldMissing, src),
        "protocol Pushable { hp: u8 }\nactor Crate: Pushable 8x8 { // a crate\n  hp: u8\n  wait 1\n}\nscene Main { spawn Crate() }\n"
    );
}

#[test]
fn rv258_f2_a_binding_read_only_in_a_template_hole_is_kept() {
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x = bump()\n  text \"{x}\" at (1, 1)\n}\n";
    assert_eq!(suggestions_of(Code::NoResult, src), 0);
    let src = "var n: u8 = 0\nproc bump() { n += 1 }\nscene Main {\n  let x = bump()\n  text \"{x + 1}\" at (1, 1)\n}\n";
    assert_eq!(suggestions_of(Code::NoResult, src), 0);
}
