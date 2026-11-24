//! A protocol no kind conforms to is never live (03 ▸ Protocols, Revision
//! 1366): `std.grid.slide`'s `if let s = shoved` narrows a `Pushable?` in
//! a game with no `Pushable`, and the backend refused the field its body
//! writes (`a field of a protocol no kind conforms to`) until the rule
//! said the body never runs. Each form the language narrows with lowers,
//! and a `for` or an `any`/`all` over the protocol visits no member. A
//! union variant holding one is still selected by its tag, so its arms and
//! clauses lower too (Revision 1368).

use ldh_ir::lir::{Op, Operand, Term};

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// A record and a protocol over it, with no kind conforming.
const NEVER: &str = "record Cell { x: i8, y: i8 }\nprotocol P { cell: Cell }\nvar seen: u8 = 0\n";

fn lowered(text: &str) -> ldh_ir::lir::Program {
    match lower_text("p", text) {
        Ok(p) => p,
        Err(e) => panic!("refused: {e}"),
    }
}

/// `if let s = p` of a `P?`: the body never runs, so its write through
/// `s` lowers as unreachable rather than refusing.
#[test]
fn an_if_let_body_of_a_protocol_no_kind_conforms_to_lowers() {
    lowered(&format!(
        "{HEAD}{NEVER}task poke(p: P?) {{\n  if let s = p {{ s.cell = Cell(x: 1, y: 2) }}\n  wait 1\n}}\nscene S {{\n  await poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// Its `else` path is what runs, so a store there is live and lowers too.
#[test]
fn the_else_of_such_an_if_let_still_lowers_its_store() {
    let p = lowered(&format!(
        "{HEAD}{NEVER}task poke(p: P?) {{\n  if let s = p {{ s.cell = Cell(x: 1, y: 2) }} else {{ seen = 5 }}\n  wait 1\n}}\nscene S {{\n  await poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 5), "the `else`'s `seen = 5` is lowered");
}

/// `guard let s = p else { return }`: only the `else` runs, and what
/// follows the guard is unreachable, its write through `s` included.
#[test]
fn a_guard_let_of_one_lowers_its_else_and_not_what_follows() {
    lowered(&format!(
        "{HEAD}{NEVER}proc poke(p: P?) {{\n  guard let s = p else {{ return }}\n  s.cell = Cell(x: 1, y: 2)\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// `let … else` is the guard's one-clause form: the same rule.
#[test]
fn a_let_else_of_one_lowers_its_else_and_not_what_follows() {
    lowered(&format!(
        "{HEAD}{NEVER}proc poke(p: P?) {{\n  let s = p else {{ return }}\n  s.cell = Cell(x: 1, y: 2)\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// `p?.flip` is a chain through a value that is always `none`: the link
/// is absent, so the field it names is never read.
#[test]
fn an_optional_chain_through_one_is_always_none() {
    lowered(&format!(
        "{HEAD}{NEVER}fn flipped(p: P?) -> bool {{\n  if p?.flip ?? false {{ return true }}\n  return false\n}}\nscene S {{\n  if flipped(none) {{ seen = 1 }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// A `for` over the protocol visits no member: its body never lowers, so
/// a write through the binder does not refuse, and no walk is emitted.
#[test]
fn a_for_over_one_lowers_no_body() {
    let p = lowered(&format!(
        "{HEAD}{NEVER}scene S {{\n  for q in P {{ q.cell = Cell(x: 1, y: 2) }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(walks(&p), 0, "no `for` walk is emitted");
}

/// `any` over it is false and `all` is true: no member can settle either,
/// so neither emits a walk.
#[test]
fn any_and_all_over_one_lower_and_settle_at_once() {
    let p = lowered(&format!(
        "{HEAD}{NEVER}var a: bool = false\nvar l: bool = true\nscene S {{\n  a = any(P, it.cell.x == 0)\n  l = all(P, it.cell.x == 0)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(walks(&p), 0, "no walk is emitted");
}

/// A union whose first payload is a protocol no kind conforms to: its tag
/// is independent of the payload's liveness (03 ▸ Protocols, Revision
/// 1368), so a pattern of that variant matches by its tag.
const UNION: &str = "record Cell { x: i8, y: i8 }\nprotocol P { cell: Cell }\nunion U { A(p: P), B(n: u8) }\nvar u: U = .B(n: 1)\nvar seen: u8 = 0\n";

/// `if let .A(p) = u` tests the tag, which `.A` can hold, so both paths
/// lower (Revision 1368).
#[test]
fn an_if_let_of_a_variant_holding_a_never_live_protocol_lowers_both_paths() {
    let p = lowered(&format!(
        "{HEAD}{UNION}scene S {{\n  if let .A(q) = u {{ seen = 1 }} else {{ seen = 7 }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 1), "the `then` path is lowered");
    assert!(stores(&p, 7), "the `else` path is lowered");
}

/// `guard let .A(p) = u else { return }`: what follows the guard is live
/// when the tag is `.A` (Revision 1368).
#[test]
fn a_guard_let_of_such_a_variant_lowers_what_follows() {
    let p = lowered(&format!(
        "{HEAD}{UNION}proc poke() {{\n  guard let .A(q) = u else {{ seen = 7; return }}\n  seen = 1\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 1), "what follows the guard is lowered");
    assert!(stores(&p, 7), "the `else` path is lowered");
}

/// A `match` arm binding it is lowered too: its test is the tag.
#[test]
fn a_match_arm_binding_it_is_lowered() {
    let p = lowered(&format!(
        "{HEAD}{UNION}scene S {{\n  match u {{\n    .A(q) => {{ seen = 1 }}\n    .B(n) => {{ seen = 9 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 1), "the `.A` arm's `seen = 1` is lowered");
    assert!(stores(&p, 9), "the `.B` arm's `seen = 9` is lowered");
}

/// A field read through such a binder is now reachable, and the backend
/// refuses it by name (`field_slot`; Revision 1368).
#[test]
fn a_field_through_such_a_binders_value_refuses_by_name() {
    let e = lower_text(
        "p",
        &format!(
            "{HEAD}{UNION}scene S {{\n  if let .A(q) = u {{ q.cell = Cell(x: 1, y: 2) }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect_err("a field of a protocol no kind conforms to");
    assert!(
        e.to_string()
            .contains("a field of a protocol no kind conforms to"),
        "{e}"
    );
}

/// A `kill` of such a binder's value, directly or through a proc's
/// parameter, kills nothing: the value is `none`, the interpreter stops at
/// its dead-actor check, and the ROM, which makes no debug checks, does
/// nothing (patterns.md Errata 162; leaf `hOdqLS`). Through the parameter
/// the kill-pending bit was set in the byte at the address of a `none`
/// reference, $0000.
#[test]
fn a_kill_of_such_a_binders_value_kills_nothing() {
    let binder = lowered(&format!(
        "{HEAD}{UNION}scene S {{\n  match u {{\n    .A(q) => {{ kill q }}\n    .B(n) => {{ seen = 9 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(!kills(&binder), "a kill through the binder is lowered");
    assert!(stores(&binder, 9), "the `.B` arm is lowered");
    let param = lowered(&format!(
        "{HEAD}{UNION}proc k(p: P) {{\n  kill p\n}}\nscene S {{\n  if let .A(q) = u {{ k(q) }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(!kills(&param), "a kill through a parameter is lowered");
}

/// Whether any block of the program or of a routine sets an actor's
/// kill-pending bit (`or $40`, kills.rs).
fn kills(p: &ldh_ir::lir::Program) -> bool {
    p.scripts
        .iter()
        .map(|s| &s.blocks)
        .chain(p.routines.iter().map(|r| &r.blocks))
        .flatten()
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                Op::Bin {
                    op: ldh_ir::lir::Arith::Or,
                    b: Operand::Imm { value: 0x40, .. },
                    ..
                }
            )
        })
}

/// Whether any block of the program or of a routine stores the immediate
/// `value` to a place (not to a temporary).
fn stores(p: &ldh_ir::lir::Program, value: i64) -> bool {
    p.scripts
        .iter()
        .map(|s| &s.blocks)
        .chain(p.routines.iter().map(|r| &r.blocks))
        .flatten()
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                Op::Copy {
                    dst,
                    src: Operand::Imm { value: v, .. },
                } if *v == value && !matches!(dst, Operand::Tmp { .. })
            )
        })
}

/// The `for` walks in the program.
fn walks(p: &ldh_ir::lir::Program) -> usize {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter(|b| matches!(b.term, Term::ForPool { .. } | Term::ForNext { .. }))
        .count()
}
