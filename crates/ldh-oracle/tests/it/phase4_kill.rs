//! Leaf CcoFoi, for 04 ▸ 3's collision pairs (Revision 310): phase 4
//! tests a pair's two slots once per side, before that side's `on hit`
//! handlers are entered, so a side whose handler kills the other slot
//! still enters its own remaining handlers for the pair, and the younger
//! side then fires none. Pinned on the interpreter, which the ROM cannot
//! reach yet (the lowering refuses a `kill` of another actor).

use ldh_ir::Input;

const PROGRAM: &str = "game G { target: dmg, edition: 1 }
var hits_after: u8 = 0
var b_hits: u8 = 0
actor A 8x8 {
  on hit B as b { kill b }
  on hit B as b {
    if !b.alive { hits_after += 1 }
  }
}
actor B 8x8 {
  on hit A { b_hits += 1 }
}
scene S {
  spawn A(pos: (8, 8))
  spawn B(pos: (10, 8))
  loop { wait 1 }
}
start S
";

#[test]
fn a_side_that_kills_the_other_slot_enters_its_remaining_handlers() {
    let parses = vec![ldh_syntax::check("g.ldh", PROGRAM)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let input = Input {
        ticks: 2,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let trace = ldh_interp::trace(&checked, &input).expect("runs");
    // The spawns go live at tick 0's end, so they first overlap in tick 1.
    let first = &trace[1];
    // A, the older, fires both handlers: the second sees B killed.
    assert_eq!(first.vars["hits_after"], 1, "{:?}", first.vars);
    // B's side fires nothing: its slot was killed this tick.
    assert_eq!(first.vars["b_hits"], 0, "{:?}", first.vars);
    assert_eq!(first.actors.iter().filter(|a| a.kind == "B").count(), 0);
}
