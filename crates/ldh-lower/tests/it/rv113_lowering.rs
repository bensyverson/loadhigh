//! Review rv113's lowering side (leaf 37VvNc): temporaries counted in
//! bytes, the temporaries an `emit` keeps, a `goto` that leaves a `for`
//! body, an `emit` in a `for` body's place store, a slot group scoped to
//! the scenes that hold it, and the stack kept clear.

use ldh_ir::lir::{self, Op, Operand, Term};
use ldh_ir::{LayoutItem, ScopedScenes};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn script<'a>(p: &'a lir::Program, name: &str) -> &'a lir::Script {
    p.scripts
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no script {name}"))
}

fn ops(s: &lir::Script) -> Vec<&Op> {
    s.blocks.iter().flat_map(|b| &b.ops).collect()
}

/// A `u16` temporary takes two bytes, so the next starts past both
/// (patterns.md §1: `hT0`…`hT7` are bytes).
#[test]
fn temporaries_are_counted_in_bytes() {
    let text = "game P { target: dmg, edition: 1 }
var big: u16 = 300
var v: u8 = 5
var w: u16 = 0
scene S {
  every frame {
    let x = big
    let y = v + 1
    w = x
    v = y
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let s = script(&p, "S.every frame");
    let tmps: Vec<(u8, u16)> = ops(s)
        .iter()
        .filter_map(|op| match op {
            Op::Copy {
                dst: Operand::Tmp { index, ty },
                ..
            }
            | Op::Bin {
                dst: Operand::Tmp { index, ty },
                ..
            } => Some((*index, ty.bytes() as u16)),
            _ => None,
        })
        .collect();
    assert_eq!(tmps, [(0, 2), (2, 1)], "{s:#?}");
}

/// Eight bytes of HRAM temporaries, not eight values: a ninth byte goes
/// to the script's spill area (leaf CF81Kl; this test held it refused
/// until the spill area lifted the limit), and no temporary is left
/// numbered past the eight.
#[test]
fn a_ninth_temporary_byte_goes_to_the_spill_area() {
    let text = "game P { target: dmg, edition: 1 }
var a: u16 = 1
var w: u16 = 0
scene S {
  every frame {
    let p = a
    let q = a
    let r = a
    let s = a
    let t = (w == 0)
    w = p
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).expect("a ninth byte lowers");
    let spill = p
        .memory
        .symbols
        .iter()
        .find(|s| s.name.starts_with("wSpill"))
        .expect("a spill area");
    assert_eq!(spill.bytes, 1, "{spill:?}");
    let mut spilled = 0;
    for s in &p.scripts {
        for b in &s.blocks {
            for op in &b.ops {
                let text = format!("{op:?}");
                assert!(
                    !text.contains("Tmp { index: 8") && !text.contains("Tmp { index: 9"),
                    "{op:?}"
                );
                spilled += usize::from(text.contains(&format!("address: {}", spill.address)));
            }
        }
    }
    assert!(spilled > 0, "nothing reads or writes the spill area");
}

/// An `emit` is a call, whose handlers use the temporaries too: it names
/// the bytes the `let`s before it hold, which the backend keeps across it.
#[test]
fn an_emit_names_the_temporary_bytes_live_across_it() {
    let text = "game P { target: dmg, edition: 1 }
var big: u16 = 300
var v: u8 = 5
var w: u16 = 0
actor A 8x8 {
  on ping { v = v + 1 }
}
scene S {
  every frame {
    emit ping
    let x = big
    let y = v + 1
    emit ping
    w = x
    v = y
  }
  spawn A
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let kept: Vec<u8> = ops(script(&p, "S.every frame"))
        .iter()
        .filter_map(|op| match op {
            Op::Emit { live_temps, .. } => Some(*live_temps),
            _ => None,
        })
        .collect();
    assert_eq!(kept, [0, 3]);
}

/// F1 keeps the owner's base on the stack through a `for` body, so a
/// `goto` there (which ends the script) restores it first.
#[test]
fn a_goto_in_a_for_body_restores_the_base_first() {
    let text = "game P { target: dmg, edition: 1 }
actor B 8x8 { }
pool bs: B[2]
scene S {
  on press a {
    for b in bs { goto T }
  }
  spawn B in bs
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let s = script(&p, "S.on press a");
    let at = s
        .blocks
        .iter()
        .find(|b| matches!(b.term, Term::GotoScene { .. }))
        .unwrap_or_else(|| panic!("no goto: {s:#?}"));
    assert_eq!(at.ops.last(), Some(&Op::LeaveFor), "{s:#?}");
    // A `goto` outside a `for` body leaves no base to restore.
    let t = "game P { target: dmg, edition: 1 }
scene S {
  on press a { goto T }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    let p = lower_text("p", t).unwrap();
    assert!(!ops(script(&p, "S.on press a")).contains(&&Op::LeaveFor));
}

/// In a `for` body the base is the item, so the place store an `emit`
/// there needs (and with it K8 raise's emitter slot) goes before the loop,
/// where the base is the owner's.
#[test]
fn an_emit_in_a_for_body_stores_its_place_before_the_loop() {
    let text = "game P { target: dmg, edition: 1 }
var a: u8 = 0
actor K 8x8 {
  id: u8 = 0
  on press a {
    for o in ks {
      if o.id == 1 { emit go }
    }
  }
  on go {
    wait 2
    a += 1
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let s = script(&p, "K.on press a");
    let (head, body, done) = s
        .blocks
        .iter()
        .enumerate()
        .find_map(|(i, b)| match b.term {
            Term::ForPool { body, done, .. } => Some((i, body, done)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no for: {s:#?}"));
    assert!(
        matches!(s.blocks[head].ops.last(), Some(Op::EmitPlace(_))),
        "{s:#?}"
    );
    for (i, b) in s.blocks.iter().enumerate() {
        if i >= body && i != done && i != head {
            assert!(
                !b.ops.iter().any(|op| matches!(op, Op::EmitPlace(_))),
                "a place store in the loop: {s:#?}"
            );
        }
    }
}

/// A slot group that some scenes hold and others do not reads another
/// scene's bytes there, so its paths and its pool's count are compared
/// only in the scenes that hold it (06 ▸ The target seam).
#[test]
fn a_group_of_some_scenes_is_scoped_to_them() {
    let text = "game P { target: dmg, edition: 1 }
actor M 8x8 { id: u8 = 7 }
actor N 8x8 { id: u8 = 1 }
pool ms: M[2]
scene A {
  spawn M in ms
  spawn N
  wait 3
  goto C
}
scene B {
  spawn M in ms
  spawn N
  loop { yield }
}
scene C {
  spawn N
  loop { yield }
}
start A
";
    let p = lower_text("p", text).unwrap();
    let layout = ldh_lower::layout_map(&p);
    let scoped = layout
        .items
        .iter()
        .find_map(|i| match i {
            LayoutItem::Scoped(m) => Some(m),
            _ => None,
        })
        .expect("a $scoped item");
    let ab = ScopedScenes::Many(vec!["A".into(), "B".into()]);
    for path in ["actors.M[0].", "actors.M[1].", "pools.ms"] {
        assert_eq!(scoped.get(path), Some(&ab), "{path}: {}", layout.to_json());
    }
    // N lives in every scene: compared in all of them.
    assert_eq!(scoped.get("actors.N[0]."), None);
    let back = ldh_ir::Layout::from_json(&layout.to_json()).unwrap();
    assert_eq!(back, layout);
}

/// 06 ▸ Memory layout keeps the top 256 bytes of WRAM for the stack: no
/// state reaches past $DF00.
#[test]
fn the_state_stays_below_the_stack() {
    // Each P is a 14-byte record on a 16-byte stride from $C030 (the
    // program words grew by wRng and wSfxReq in leaf rFk4FV, moving it from
    // $C020 and this boundary down one slot), so 493
    // slots end at $DEFE and 494 at $DF0E, inside WRAM but on the stack.
    for (n, fits) in [(493u16, true), (494, false)] {
        let text = format!(
            "game P {{ target: dmg, edition: 1 }}
var c: u8 = 0
actor P 8x8 {{
  every frame {{ c += 1 }}
}}
pool ps: P[{n}]
scene S {{
  spawn P in ps
  loop {{ yield }}
}}
start S
"
        );
        match lower_text("p", &text) {
            Ok(p) => {
                assert!(fits, "{n}: lowered, end {:#06x}", p.memory.end);
                assert!(p.memory.end <= 0xDF00, "{n}: end {:#06x}", p.memory.end);
            }
            Err(e @ LowerError::Unsupported { .. }) => {
                assert!(!fits, "{n}: {e}");
                let text = e.to_string();
                assert!(text.contains("WRAM"), "{n}: {text}");
                // A refusal with no source line names none.
                assert!(text.starts_with("the backend"), "{n}: {text}");
            }
            Err(e) => panic!("{n}: {e}"),
        }
    }
}

// Review rv114, folded into leaf 37VvNc.

/// rv114 F1: `every N` first fires N ticks after its owner starts (04 §3),
/// and the T record's walk counts its timer at the owner's first turn, so
/// it starts at N + 1; the rearm stays N.
#[test]
fn an_every_timer_starts_one_past_its_period() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every 256 { n += 1 }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let t = crate::support::scene(&p, "S")
        .trails
        .iter()
        .find(|t| t.trigger == lir::Trigger::Every(256))
        .unwrap();
    assert_eq!(t.idle, lir::Idle::Timer(257));
    let s = script(&p, "S.every 256");
    assert!(
        s.blocks
            .iter()
            .any(|b| b.term == Term::End(lir::EndAction::Rearm(256))),
        "{s:#?}"
    );
}

/// N + 1 must fit the timer's 16 bits: `every 65535` is refused by name.
#[test]
fn an_every_of_65535_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every 65535 { n += 1 }
  loop { yield }
}
start S
";
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains("65,534"), "{what}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// rv114 F2: an `every N` whose body waits keeps its own phase while the
/// body runs (04 §3), which one T record cannot hold beside the body's
/// wait: refused by name, as patterns.md has no row for it.
#[test]
fn an_every_whose_body_waits_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every 3 {
    n += 1
    wait 1
  }
  loop { yield }
}
start S
";
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("`every N` whose body waits"), "{what}");
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// rv114 F3: a `u8` against an `i8` compares in one byte: a negative `i8`
/// decides it, else both compare as `u8` (rows C5 and C1-C7), with no
/// widening `Cast`, which has no row.
#[test]
fn a_u8_against_an_i8_branches_on_the_sign_with_no_cast() {
    let text = "game P { target: dmg, edition: 1 }
var u: u8 = 200
var s: i8 = -1
var w: u8 = 0
scene S {
  every frame {
    if u > s { w = 1 }
    if s < u { w = 2 }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let s = script(&p, "S.every frame");
    assert!(
        !ops(s).iter().any(|op| matches!(op, Op::Cast { .. })),
        "{s:#?}"
    );
    for b in &s.blocks {
        if let Term::If {
            cond: lir::Cond::Compare { a, b: c, .. },
            ..
        } = &b.term
        {
            assert_eq!(a.ty(), c.ty(), "{s:#?}");
            assert_eq!(a.ty().bytes(), 1, "{s:#?}");
        }
    }
}
