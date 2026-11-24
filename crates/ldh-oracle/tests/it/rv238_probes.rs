//! Review rv238's F1 on the ROM (crates/ldh-lower/tests/it/rv238_probes.rs):
//! the dead code after a construct that leaves in every path is lowered
//! but must never run. The guard's `else` here is all-leaving, so `seen`
//! reads 0 on the interpreter tick by tick; it is `revealed` only if a
//! block the guard's `else` left closed came back reachable on the ROM.

use crate::rv114_probes::{must_agree, ticks};

/// `from` and `to` say where the dead tail goes: the `if`/`else` returns
/// either way, so `seen = 9` after it never runs.
fn program(tail: &str) -> String {
    format!(
        "game Rv238Dead {{ target: dmg, edition: 1 }}
record Cell {{ x: i8, y: i8 }}
protocol Q {{ cell: Cell }}
var seen: u8 = 0
proc poke(p: Q?) {{
  guard let s = p else {{
    {tail}
  }}
  s.cell = Cell(x: 1, y: 2)
  seen = 2
}}
scene S {{
  poke(none)
  wait 1
  wait 1
  loop {{ yield }}
}}
start S
"
    )
}

/// The if/else that both return, followed by dead code.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_dead_code_after_an_all_leaving_if_never_runs_on_the_rom() {
    must_agree(
        "rv238-dead-if",
        &program("if seen == 0 { return } else { return }\n    seen = 9"),
        &ticks(6),
    );
}

/// A `match` whose every arm returns.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_dead_code_after_an_all_leaving_match_never_runs_on_the_rom() {
    must_agree(
        "rv238-dead-match",
        &program("match seen {\n      0 => { return }\n      _ => { return }\n    }\n    seen = 9"),
        &ticks(6),
    );
}

/// `repeat 1 { return }`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_dead_code_after_a_repeat_that_always_leaves_never_runs_on_the_rom() {
    must_agree(
        "rv238-dead-repeat",
        &program("repeat 1 { return }\n    seen = 9"),
        &ticks(6),
    );
}

/// `for i in 0..3 { return }`.
#[test]
fn dead_code_after_a_for_that_always_leaves_never_runs_on_the_rom() {
    must_agree(
        "rv238-dead-for",
        &program("for i in 0..3 { return }\n    seen = 9"),
        &ticks(6),
    );
}
