//! Review rv238's interpreter half of the `guard let` finding
//! (crates/ldh-lower/tests/it/rv238_probes.rs): a `guard let`'s `else` may
//! end in any construct that leaves in every path. The checker accepts
//! these; the interpreter runs the `else` and never reaches the code after
//! the guard, so the lowerer's `internal lowering error: a `guard let`'s
//! `else` that falls through` is not the program's behavior.

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game G { target: dmg, edition: 1 }
record Cell { x: i8, y: i8 }
protocol Q { cell: Cell }
var seen: u8 = 0
var k: u8 = 2
";

/// A `match` whose every arm returns, in the guard's `else`: the interpreter
/// takes the `_` arm and returns from the proc; `seen` stays 0.
#[test]
fn a_guard_else_ending_in_an_all_leaving_match_runs_and_leaves() {
    let src = &format!(
        "{HEAD}proc poke(p: Q?) {{
  guard let s = p else {{
    match k {{
      0 => {{ seen = 1; return }}
      _ => {{ return }}
    }}
  }}
  s.cell = Cell(x: 1, y: 2)
  seen = 2
}}
scene S {{
  poke(none)
  wait 1
}}
start S
"
    );
    let files = parse_clean("rv238-guard-match.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    assert_eq!(
        rs[0].vars["seen"], 0,
        "the else runs, its match leaves, and what follows the guard never runs"
    );
}

/// The `if`/`else` both returning, followed by a statement that is therefore
/// dead: the interpreter never runs `seen = 9`, so the guard's else leaves.
#[test]
fn a_guard_else_whose_all_leaving_if_is_followed_by_dead_code_runs_and_leaves() {
    let src = &format!(
        "{HEAD}proc poke(p: Q?) {{
  guard let s = p else {{
    if seen == 0 {{ return }} else {{ return }}
    seen = 9
  }}
  s.cell = Cell(x: 1, y: 2)
  seen = 2
}}
scene S {{
  poke(none)
  wait 1
}}
start S
"
    );
    let files = parse_clean("rv238-guard-if-dead.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    assert_eq!(
        rs[0].vars["seen"], 0,
        "the dead statement after the all-leaving if never runs"
    );
}

/// `repeat 1 { return }` in the `else`: one pass, then the proc returns.
#[test]
fn a_guard_else_ending_in_a_repeat_that_always_leaves_runs_and_leaves() {
    let src = &format!(
        "{HEAD}proc poke(p: Q?) {{
  guard let s = p else {{
    repeat 1 {{ return }}
  }}
  s.cell = Cell(x: 1, y: 2)
  seen = 2
}}
scene S {{
  poke(none)
  wait 1
}}
start S
"
    );
    let files = parse_clean("rv238-guard-repeat.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    assert_eq!(rs[0].vars["seen"], 0, "the repeat's pass returns");
}

/// A `for` over a range that surely runs a pass, every pass of which
/// leaves: the first pass returns.
#[test]
fn a_guard_else_ending_in_a_for_that_always_leaves_runs_and_leaves() {
    let src = &format!(
        "{HEAD}proc poke(p: Q?) {{
  guard let s = p else {{
    for i in 0..3 {{ return }}
  }}
  s.cell = Cell(x: 1, y: 2)
  seen = 2
}}
scene S {{
  poke(none)
  wait 1
}}
start S
"
    );
    let files = parse_clean("rv238-guard-for.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    assert_eq!(rs[0].vars["seen"], 0, "the range's first pass returns");
}

/// A scene's `loop` never exits without a `break`: the guard's `else`
/// loops forever, and `seen = 2` after the guard never runs.
#[test]
fn a_guard_else_ending_in_an_infinite_loop_runs_and_leaves() {
    let src = &format!(
        "{HEAD}var r: Q? = none
scene S {{
  guard let s = r else {{
    loop {{ yield }}
  }}
  seen = 2
  loop {{ yield }}
}}
start S
"
    );
    let files = parse_clean("rv238-guard-loop.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    assert_eq!(rs[0].vars["seen"], 0, "the else's loop never leaves");
}
