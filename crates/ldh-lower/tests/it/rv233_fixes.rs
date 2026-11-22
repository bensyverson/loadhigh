//! Review rv233's two regressions of eb73cef4 ("Lowers a narrowing of a
//! protocol no kind conforms to as unreachable").
//!
//! F1: a union variant's tag is independent of its payload's liveness —
//! `var u: U` starts at the union's first payload at its type's defaults
//! (03 ▸ Protocols, Revision 800) — so a pattern that binds a protocol no
//! kind conforms to in a payload still matches by its tag, and its body is
//! lowered. Only a test that is itself a liveness test (a constant, member
//! or row pattern against a never-live optional) is skipped.
//!
//! F2: an `if` whose every branch has ended does not enter its join, so an
//! `else` that leaves in every branch is closed as the interpreter reads
//! it (03 ▸ Protocols, Revision 1368).

use ldh_ir::lir::{Op, Operand};

use crate::support::lower_text;

const HEAD: &str = "game G { target: dmg, edition: 1 }
record Cell { x: i8, y: i8 }
protocol P { cell: Cell }
var seen: u8 = 0
union U { A(p: P), B(n: u8) }
var u: U
";

fn lowered(text: &str) -> ldh_ir::lir::Program {
    match lower_text("p", text) {
        Ok(p) => p,
        Err(e) => panic!("refused: {e}"),
    }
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

// ---- F1: a variant's tag is the test, whatever its payload's type ----

/// A `match` over a defaulted `U` runs its first arm on the interpreter,
/// so both arms' bodies lower.
#[test]
fn a_match_arm_binding_a_never_live_payload_is_lowered() {
    let p = lowered(&format!(
        "{HEAD}scene S {{\n  match u {{\n    .A(q) => {{ seen = 11 }}\n    .B(n) => {{ seen = 22 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 11), "the `.A` arm's body is lowered");
    assert!(stores(&p, 22), "the `.B` arm's body is lowered");
}

/// Its `if let` form: the tag is A on a defaulted `U`, so the body runs.
#[test]
fn an_if_let_of_a_never_live_payload_lowers_its_body() {
    let p = lowered(&format!(
        "{HEAD}scene S {{\n  if let .A(q) = u {{ seen = 11 }} else {{ seen = 22 }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 11), "the `then` body is lowered");
    assert!(stores(&p, 22), "the `else` body is lowered");
}

/// Its `guard let` form: the tag matches, so what follows the guard is
/// live.
#[test]
fn a_guard_let_of_a_never_live_payload_lowers_what_follows() {
    let p = lowered(&format!(
        "{HEAD}proc poke() {{\n  guard let .A(q) = u else {{ seen = 22; return }}\n  seen = 11\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(stores(&p, 11), "what follows the guard is lowered");
    assert!(stores(&p, 22), "the `else` body is lowered");
}

/// A field read through the payload binder is now reachable, and
/// `field_slot` refuses it by name: the backend catching up, not a skip.
#[test]
fn a_field_through_a_never_live_payload_refuses_by_name() {
    let e = lower_text(
        "p",
        &format!(
            "{HEAD}scene S {{\n  match u {{\n    .A(q) => {{ q.cell = Cell(x: 1, y: 2) }}\n    .B(n) => {{ seen = 22 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect_err("a field of a protocol no kind conforms to");
    assert!(
        e.to_string()
            .contains("a field of a protocol no kind conforms to"),
        "{e}"
    );
}

// ---- F2: an `if` whose every branch ends does not enter its join ----

/// A `guard let` whose `else` ends in an `if`/`else` that both `return`
/// falls through in no case, so the guard's continuation is closed as the
/// interpreter reads it.
#[test]
fn a_guard_else_that_returns_from_both_branches_is_closed() {
    let p = lowered(&format!(
        "{HEAD}proc poke(p: P?) {{\n  guard let s = p else {{\n    if seen == 0 {{ return }} else {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 1\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(
        !stores(&p, 1),
        "what follows the never-held guard is unreachable"
    );
}

/// The same through a union's `guard let`, whose else `guard_variant`
/// closes by the same rule.
#[test]
fn a_union_guard_else_that_returns_from_both_branches_is_closed() {
    lowered(&format!(
        "{HEAD}proc poke() {{\n  guard let .A(q) = u else {{\n    if seen == 0 {{ return }} else {{ return }}\n  }}\n  seen = 1\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// A plain `if`/`else` whose arms both `return` ends its block: the code
/// after it still lowers, but nothing reaches it.
#[test]
fn an_if_whose_arms_both_return_does_not_enter_its_join() {
    lowered(&format!(
        "{HEAD}proc poke(c: bool) {{\n  if c {{ return }} else {{ return }}\n  seen = 1\n}}\nscene S {{\n  poke(false)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// The same with `goto` in both arms.
#[test]
fn an_if_whose_arms_both_goto_does_not_enter_its_join() {
    lowered(&format!(
        "{HEAD}scene A {{\n  if seen == 0 {{ goto B }} else {{ goto B }}\n}}\nscene B {{\n  loop {{ yield }}\n}}\nstart A\n"
    ));
}
