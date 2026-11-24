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
    // Not through a spawn's binding, which takes else { return } since
    // leaf 2OtNqN (the next test): an optional field read has no edit.
    let src = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\nvar n: u8 = 0\nproc p(b: Ball?) {\n  n = b.vx\n}\nscene Main { wait 1 }\n";
    assert_eq!(suggestions_of(Code::OptionalUnchecked, src), 0);
}

#[test]
fn a_read_through_a_spawn_binding_takes_else_return_at_the_spawn() {
    let src = format!("var n: u8 = 0\n{}", spawned("  n = b.vx\n"));
    assert_eq!(
        suggested(Code::OptionalUnchecked, &src),
        src.replace("in balls\n", "in balls else { return }\n")
    );
}

#[test]
fn a_spawn_binding_in_a_body_with_a_result_takes_no_else() {
    let src = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\npool balls: Ball[2]\nproc p() -> u8 {\n  let b = spawn Ball() in balls\n  return b.vx\n}\nvar n: u8 = 0\nscene Main {\n  n = p()\n  wait 1\n}\n";
    assert_eq!(suggestions_of(Code::OptionalUnchecked, src), 0);
}

fn watcher(body: &str) -> String {
    format!(
        "actor Ball 8x8 {{\n  wait 1\n}}\nvar watched: Ball? = none\nactor P 8x8 {{\n  target: Ball? = none\n  m: px = 0\n  loop {{\n{body}    wait 1\n  }}\n}}\nscene Main {{\n  spawn P()\n  loop {{ wait 1 }}\n}}\n"
    )
}

#[test]
fn an_unwrapped_field_is_bound_to_a_new_local_read_in_its_block() {
    let src = watcher("    if let target {\n      m = target.pos.x + target.pos.y\n    }\n");
    assert_eq!(
        suggested(Code::UnwrapNotLocal, &src),
        watcher("    if let t = target {\n      m = t.pos.x + t.pos.y\n    }\n")
    );
}

#[test]
fn a_guarded_var_is_bound_to_a_new_local_read_after_the_guard() {
    let src = watcher("    guard let watched else { return }\n    m = watched.pos.x\n");
    assert_eq!(
        suggested(Code::UnwrapNotLocal, &src),
        watcher("    guard let t = watched else { return }\n    m = t.pos.x\n")
    );
}

#[test]
fn an_unwrapped_field_written_in_its_block_takes_no_edit() {
    // A write would land on the new local, not the field.
    let src = watcher("    if let target {\n      target = none\n    }\n");
    assert_eq!(suggestions_of(Code::UnwrapNotLocal, &src), 0);
}

fn paddles(stmts: &str) -> String {
    format!(
        "actor Paddle 8x8 {{\n  wait 1\n}}\npool paddles: Paddle[2]\nvar n: px = 0\nscene Main {{\n{stmts}  wait 1\n}}\n"
    )
}

#[test]
fn a_write_through_a_pooled_kind_goes_to_its_pools_first() {
    let src = paddles("  Paddle.pos.y = 3\n");
    assert_eq!(
        suggested(Code::NotSingleKind, &src),
        paddles("  paddles.first?.pos.y = 3\n")
    );
}

#[test]
fn a_read_through_a_pooled_kind_takes_no_edit() {
    // paddles.first?.pos.y may be none, which n cannot hold.
    let src = paddles("  n = Paddle.pos.y\n");
    assert_eq!(suggestions_of(Code::NotSingleKind, &src), 0);
}
