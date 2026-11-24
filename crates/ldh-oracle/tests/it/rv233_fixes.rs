//! Review rv233's two regressions of eb73cef4
//! (crates/ldh-lower/tests/it/rv233_fixes.rs): the interpreter and the ROM
//! must agree.
//!
//! F1: a union variant's tag is independent of its payload's liveness, so a
//! `match` arm, an `if let` or a `guard let` of a variant whose payload is a
//! protocol no kind conforms to still runs (03 ▸ Protocols, Revision 1368).
//! The probe's shape: `var u: U` starts at the union's first payload at its
//! type's defaults (Revision 800), so the tag is `.A` over a `none` payload.
//!
//! F2: an `if` whose every branch has ended does not enter its join, so an
//! `else` that leaves in every branch is closed as the interpreter reads it
//! (Revision 1368).

use crate::rv114_probes::{must_agree, ticks};

const HEAD: &str = "game G { target: dmg, edition: 1 }
record Cell { x: i8, y: i8 }
protocol P { cell: Cell }
var seen: u8 = 0
union U { A(p: P), B(n: u8) }
var u: U
";

/// `.A`'s payload is a protocol no kind conforms to, and the defaulted
/// union's tag is `.A`: the arm runs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv233_a_defaulted_union_variant_holding_a_never_live_protocol_agrees() {
    must_agree(
        "rv233-union-match",
        &format!(
            "{HEAD}scene S {{\n  match u {{\n    .A(q) => {{ seen = 1 }}\n    .B(n) => {{ seen = 2 }}\n  }}\n  wait 1\n}}\nstart S\n"
        ),
        &ticks(2),
    );
}

/// `if let` of the same variant.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv233_a_defaulted_union_variant_if_let_agrees() {
    must_agree(
        "rv233-union-iflet",
        &format!(
            "{HEAD}scene S {{\n  if let .A(q) = u {{ seen = 1 }} else {{ seen = 2 }}\n  wait 1\n}}\nstart S\n"
        ),
        &ticks(2),
    );
}

/// `guard let` of the same variant: the tag matches, so what follows runs.
#[test]
fn rv233_a_defaulted_union_variant_guard_agrees() {
    must_agree(
        "rv233-union-guard",
        &format!(
            "{HEAD}proc poke() {{\n  guard let .A(q) = u else {{ seen = 2; return }}\n  seen = 1\n}}\nscene S {{\n  poke()\n  wait 1\n}}\nstart S\n"
        ),
        &ticks(2),
    );
}

/// F2: a `guard let` of a `P?` whose `else` leaves from both branches of an
/// `if` is closed, so what follows it is unreachable and `seen` stays 0.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv233_a_guard_else_that_returns_from_both_branches_agrees() {
    must_agree(
        "rv233-guard-else",
        &format!(
            "{HEAD}proc poke(p: P?) {{\n  guard let s = p else {{\n    if seen == 0 {{ return }} else {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 1\n}}\nscene S {{\n  poke(none)\n  wait 1\n}}\nstart S\n"
        ),
        &ticks(2),
    );
}

/// F2: a plain `if`/`else` whose arms both `return` agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv233_an_if_whose_arms_both_return_agrees() {
    must_agree(
        "rv233-if-returns",
        "game G { target: dmg, edition: 1 }
var seen: u8 = 0
proc poke(c: bool) {
  if c { seen = 1; return } else { seen = 2; return }
}
scene S {
  poke(false)
  wait 2
}
start S
",
        &ticks(3),
    );
}

/// F2: the same with `goto` in both arms: the scene change happens.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv233_an_if_whose_arms_both_goto_agrees() {
    must_agree(
        "rv233-if-gotos",
        "game G { target: dmg, edition: 1 }
var seen: u8 = 0
scene A {
  if seen == 0 { seen = 1; goto B } else { seen = 2; goto B }
}
scene B {
  every frame { seen += 10 }
  loop { yield }
}
start A
",
        &ticks(3),
    );
}
