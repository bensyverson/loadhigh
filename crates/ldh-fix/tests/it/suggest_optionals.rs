//! The suggestions of the diagnostics audit ▸ Part 1 §5, Optionals,
//! patterns and actor references: each is left by plain `ldh fix`,
//! applied by `--all`, and the game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

const HEAD: &str = "union Shape { circle(r: u8), dot }\nvar s: Shape = Shape.dot\nvar n: u8 = 0\n";

#[test]
fn a_refutable_let_in_a_proc_takes_else_return() {
    let src = format!(
        "{HEAD}proc p() {{\n  let Shape.circle(r) = s\n  n = r\n}}\nscene Main {{ p() }}\n"
    );
    assert_eq!(
        suggested(Code::LetRefutable, &src),
        format!(
            "{HEAD}proc p() {{\n  let Shape.circle(r) = s else {{ return }}\n  n = r\n}}\nscene Main {{ p() }}\n"
        )
    );
}

#[test]
fn a_refutable_let_in_a_scene_takes_else_return() {
    let src = format!("{HEAD}scene Main {{\n  let Shape.circle(q) = s\n  n = q\n}}\n");
    assert_eq!(
        suggested(Code::LetRefutable, &src),
        format!("{HEAD}scene Main {{\n  let Shape.circle(q) = s else {{ return }}\n  n = q\n}}\n")
    );
}

#[test]
fn a_refutable_let_in_a_body_with_a_result_takes_no_edit() {
    let src = format!(
        "{HEAD}proc p() -> u8 {{\n  let Shape.circle(r) = s\n  return r\n}}\nscene Main {{ n = p() }}\n"
    );
    assert_eq!(suggestions_of(Code::LetRefutable, &src), 0);
}

#[test]
fn an_else_that_reaches_its_end_takes_a_return() {
    let src = format!("{HEAD}scene Main {{\n  guard n > 0 else {{ n = 1 }}\n  n = 2\n}}\n");
    assert_eq!(
        suggested(Code::ElseMustLeave, &src),
        format!("{HEAD}scene Main {{\n  guard n > 0 else {{ n = 1; return }}\n  n = 2\n}}\n")
    );
}

#[test]
fn an_else_in_a_body_with_a_result_takes_no_edit() {
    let src = format!(
        "{HEAD}proc p() -> u8 {{\n  guard n > 0 else {{ n = 1 }}\n  return n\n}}\nscene Main {{ n = p() }}\n"
    );
    assert_eq!(suggestions_of(Code::ElseMustLeave, &src), 0);
}

fn pong(body: &str) -> String {
    format!(
        "actor Ball 8x8 {{\n}}\nactor Paddle 8x8 {{\n  loop {{\n{body}    wait 1\n  }}\n}}\nscene Main {{\n  spawn Paddle()\n  loop {{\n    wait 1\n  }}\n}}\n"
    )
}

#[test]
fn an_unguarded_single_kind_statement_is_wrapped_in_its_alive_test() {
    let src = pong("    pos.y = Ball.pos.y\n");
    assert_eq!(
        suggested(Code::SingleKindUnguarded, &src),
        pong("    if Ball.alive { pos.y = Ball.pos.y }\n")
    );
}

#[test]
fn an_unguarded_let_takes_no_wrap() {
    // Its binding would end with the wrap.
    let src = pong("    let y = Ball.pos.y\n    pos.y = y\n");
    assert_eq!(suggestions_of(Code::SingleKindUnguarded, &src), 0);
}

fn crate_actor(fields: &str) -> String {
    format!(
        "record Cell {{ x: u8, y: u8 }}\nprotocol Pushable {{ cell: Cell, hp: u8 }}\nactor Crate: Pushable 8x8 {{\n{fields}  wait 1\n}}\nscene Main {{ spawn Crate() }}\n"
    )
}

#[test]
fn a_missing_protocol_field_is_declared_in_the_actor() {
    let src = crate_actor("  hp: u8 = 3\n");
    assert_eq!(
        suggested(Code::ProtocolFieldMissing, &src),
        crate_actor("  cell: Cell\n  hp: u8 = 3\n")
    );
}

#[test]
fn a_field_of_the_name_and_another_type_takes_no_edit() {
    let src = crate_actor("  cell: u8 = 0\n  hp: u8 = 3\n");
    assert_eq!(suggestions_of(Code::ProtocolFieldMissing, &src), 0);
}

fn spawned(stmts: &str) -> String {
    format!(
        "actor Ball 8x8 {{\n  vx: u8 = 0\n  wait 1\n}}\npool balls: Ball[2]\nscene Main {{\n  let b = spawn Ball() in balls\n{stmts}  wait 1\n}}\n"
    )
}

#[test]
fn a_write_through_an_unchecked_optional_is_chained() {
    let src = spawned("  b.vx = 2\n");
    assert_eq!(
        suggested(Code::OptionalUnchecked, &src),
        spawned("  b?.vx = 2\n")
    );
}

#[test]
fn a_read_of_an_unchecked_optional_takes_no_chain() {
    let src = format!("var n: u8 = 0\n{}", spawned("  n = b.vx\n"));
    assert_eq!(suggestions_of(Code::OptionalUnchecked, &src), 0);
}
