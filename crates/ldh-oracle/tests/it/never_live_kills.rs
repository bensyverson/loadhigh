//! A `kill` of a union payload whose type is a protocol no kind conforms
//! to (leaf `hOdqLS`, from review rv238's suspected finding): the payload
//! of a defaulted `var u: U` is `none` (03 ▸ Protocols, Revisions 800 and
//! 1366), so the interpreter stops at its dead-actor debug check, and the
//! ROM, which makes no debug checks, kills nothing and runs on, as at any
//! `kill` of a reference that reads `none` (patterns.md Errata 162). The
//! two agree tick by tick up to the stop. The review suspected the ROM
//! would kill slot 0; through the binder it never did (the stored
//! reference's live test), and through a proc's parameter it set the
//! kill-pending bit at the address of `none`, $0000, which the lowering
//! now leaves out (kills.rs ▸ kill_other).
//!
//! Not a checker refusal: a value of such a protocol is legal and its code
//! still checks (03 Revision 1366), and whether the `kill` runs is decided
//! at run time (the arm runs only while `u` is `.A`; a `for` over the
//! protocol never runs its body), so no refusal is both cheap and certain.

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, rom_records, ticks};

/// A `Rock` in its pool's slot 0, then, at tick 2, a `kill` of `.A`'s
/// `none` payload, written `{kill}`; `seen` is 3 once the scene runs on.
fn program(proc: &str, kill: &str) -> String {
    format!(
        "game NlKill {{ target: dmg, edition: 1 }}
record Cell {{ x: i8, y: i8 }}
protocol P {{ cell: Cell }}
var seen: u8 = 0
union U {{ A(p: P), B(n: u8) }}
var u: U
actor Rock 8x8 {{
  loop {{ yield }}
}}
pool rocks: Rock[2]
{proc}scene S {{
  spawn Rock() in rocks
  wait 2
  seen = 1
  match u {{
    .A(q) => {{ {kill} }}
    .B(n) => {{ seen = 2 }}
  }}
  seen = 3
  loop {{ yield }}
}}
start S
"
    )
}

/// The interpreter stops at tick 2; the ROM agrees on ticks 0 and 1, and
/// past the stop it keeps the Rock and runs on to `seen = 3`.
fn agrees_to_the_stop(name: &str, source: &str) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let input = |n| Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let e = ldh_interp::trace(&checked, &input(3)).expect_err("the kill stops");
    assert!(format!("{e:?}").contains("DeadActor"), "{e:?}");
    ldh_interp::trace(&checked, &input(2)).expect("the ticks before it run");
    must_agree(name, source, &ticks(2));
    let Some(records) = rom_records(&format!("{name}-on"), source, &ticks(5)) else {
        return;
    };
    let last = records.last().expect("five ticks");
    assert_eq!(last.tick, 5, "{last:?}");
    let rocks: Vec<_> = last.actors.iter().filter(|a| a.kind == "Rock").collect();
    assert_eq!(rocks.len(), 1, "the ROM's kill ended the Rock: {last:?}");
    assert_eq!(rocks[0].slot, 0, "{last:?}");
    assert_eq!(
        last.vars.get("seen"),
        Some(&3),
        "the ROM did not run on past the kill: {last:?}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_of_a_never_live_union_payload_agrees_to_the_stop() {
    agrees_to_the_stop("nlk-binder", &program("", "kill q"));
}

#[test]
fn a_kill_of_a_never_live_payload_through_a_parameter_agrees_to_the_stop() {
    agrees_to_the_stop(
        "nlk-param",
        &program("proc k(p: P) {\n  kill p\n}\n", "k(q)"),
    );
}
