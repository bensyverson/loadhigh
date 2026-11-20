//! The places review rv112's fixes reach beyond its probes: each rule at
//! every construct it must cover, and what the fix makes newly lowered.

use ldh_ir::lir::{self, Cond, Op, Operand, Raise, Term};
use ldh_lower::LowerError;
use ldh_tables::Scalar;

use crate::support::{lower_text, scene};

fn script<'a>(p: &'a lir::Program, name: &str) -> &'a lir::Script {
    p.scripts
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no script {name}"))
}

fn ops(s: &lir::Script) -> Vec<&Op> {
    s.blocks.iter().flat_map(|b| &b.ops).collect()
}

fn refused(r: Result<lir::Program, LowerError>, why: &str) {
    match r {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// The raise rule of scene 0's first entry for `event`.
fn raise_of(p: &lir::Program, event: &str) -> Raise {
    let e = p.events.iter().position(|n| n == event).unwrap();
    let d = p.scenes[0]
        .dispatches
        .iter()
        .find(|d| d.event == e)
        .unwrap();
    d.entries[0].raise.clone()
}

// F1: liveness over a loop.

/// Leaf 8jXhZR: refused by name until the scene's storage kept `x`
/// (patterns.md Errata 157).
#[test]
fn a_local_read_in_a_waiting_loops_condition_is_kept_in_storage() {
    let text = "game P { target: dmg, edition: 1 }
var out: u8 = 0
scene S {
  let x: u8 = 5
  while out < x {
    out += 1
    yield
  }
  loop { yield }
}
start S
";
    crate::support::lowers_with_stored(text, 1);
}

// F2: an `emit` that runs nested on one path and at its own turn on another.

/// The probe's program: `on go`'s place is stored at the yield's resume
/// block, and never in the block the first pass runs nested.
#[test]
fn an_emit_in_an_entrys_loop_stores_its_place_at_the_resume_only() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on tick {
    yield
    n +%= 1
  }
  on go {
    loop {
      emit tick
      yield
    }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let go = script(&p, "S.on go");
    let place = scene(&p, "S").trails[2].place;
    let resumes: Vec<usize> = go
        .blocks
        .iter()
        .filter_map(|b| match b.term {
            Term::Yield { resume } => Some(resume),
            _ => None,
        })
        .collect();
    assert!(!resumes.is_empty());
    for r in resumes {
        assert_eq!(
            go.blocks[r].ops.first(),
            Some(&Op::EmitPlace(place)),
            "{go:#?}"
        );
    }
    for b in &go.blocks {
        if let Some(i) = b.ops.iter().position(|op| matches!(op, Op::Emit { .. })) {
            assert!(
                !b.ops[..i].iter().any(|op| matches!(op, Op::EmitPlace(_))),
                "a store in the block the entry runs nested: {go:#?}"
            );
        }
    }
}

/// After a waiting `while` that may run no time, an `emit` runs nested or
/// at the trail's own turn: both count.
#[test]
fn an_emit_after_a_waiting_while_counts_both_places() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on tick {
    yield
    n +%= 1
  }
  on go {
    while n < 3 {
      yield
    }
    emit tick
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        matches!(raise_of(&p, "tick"), Raise::Compare { .. }),
        "{:?}",
        raise_of(&p, "tick")
    );
}

/// After a branch that waits on one path, an `emit` lowers now, counting
/// both places (it was refused while the lowering knew one place a block).
#[test]
fn an_emit_after_a_branch_that_waits_on_one_path_counts_both_places() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on tick {
    yield
    n +%= 1
  }
  on go {
    if n > 1 {
      yield
    }
    emit tick
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(raise_of(&p, "tick"), Raise::Compare { .. }));
}

/// A `wait until` that holds at once costs no tick (T8), so code after it
/// in an entry can still run nested, and its own turn has no block of its
/// own to store the place in: such an `emit` is refused by name.
#[test]
fn an_emit_after_a_wait_until_in_an_entry_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on press a { emit go }
  on tick {
    yield
    n +%= 1
  }
  on go {
    wait until n > 1
    emit tick
  }
  loop { yield }
}
start S
";
    refused(lower_text("p", text), "after a `wait until`");
}

/// The same `emit` after a `wait until` at a trail's own turn lowers.
#[test]
fn an_emit_after_a_wait_until_at_the_own_turn_lowers() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  on tick {
    yield
    n +%= 1
  }
  loop {
    wait until n > 1
    emit tick
  }
}
start S
";
    lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
}

// F3 and F4: a kind's slot groups in walk order.

/// A kind's pools number its slots first, its single slot after them, in
/// the groups and the layout map.
#[test]
fn a_kinds_single_slot_numbers_after_its_pools() {
    let text = "game P { target: dmg, edition: 1 }
var order: u8 = 0
actor W 8x8 {
  id: u8 = 0
  every frame { order = order *% 10 +% id }
}
pool ws: W[2]
scene S {
  spawn W(id: 1)
  spawn W(id: 2) in ws
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let firsts: Vec<(Option<String>, usize)> = p
        .groups
        .iter()
        .map(|g| (g.pool.clone(), g.first_index))
        .collect();
    assert_eq!(firsts, vec![(Some("ws".to_owned()), 0), (None, 2)]);
    let single = &p.groups[1];
    let layout = ldh_lower::layout_map(&p);
    let fields: std::collections::BTreeMap<&str, _> = layout.fields().collect();
    let id = p.kinds[0].fields.iter().find(|f| f.name == "id").unwrap();
    let at = fields["actors.W[2].id"].address.base.clone();
    assert_eq!(
        at,
        ldh_ir::AddressBase::Absolute(single.slots[0] + id.offset)
    );
}

/// The probe's program, where the raise does compare slot bases: each
/// group of W sits above the one before it.
#[test]
fn a_kinds_later_pool_sits_above_its_earlier_one() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
actor W 8x8 {
  a: u16 = 0
  b: u16 = 0
  on press a { emit go }
  on go {
    yield
    n +%= 1
  }
}
pool big: W[11]
pool small: W[2]
scene S {
  spawn W in big
  spawn W in small
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap();
    let compares = p.scenes[0]
        .dispatches
        .iter()
        .flat_map(|d| &d.entries)
        .any(|e| {
            matches!(
                e.raise,
                Raise::Compare {
                    kind_places: Some(_),
                    ..
                }
            )
        });
    assert!(compares, "the program no longer compares slot bases");
    let addrs: Vec<u16> = p.groups.iter().flat_map(|g| g.slots.clone()).collect();
    assert!(addrs.windows(2).all(|w| w[0] < w[1]), "{addrs:x?}");
}

// F5: leaving a `suspend others` body by `continue`, and only the bodies
// the jump leaves.

#[test]
fn a_continue_out_of_a_suspend_body_clears_its_bit() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  loop {
    suspend others {
      wait 2
      continue
    }
  }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let clears = ops(script(&p, "S.main"))
        .into_iter()
        .filter(|op| matches!(op, Op::SuspendClear(_)))
        .count();
    assert_eq!(clears, 1);
}

/// A `break` out of a loop inside a suspend body leaves the loop, not the
/// body: it clears only the bodies inside the loop.
#[test]
fn a_break_clears_only_the_suspend_bodies_inside_its_loop() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  suspend others {
    loop {
      suspend others {
        wait 1
        break
      }
    }
    wait 1
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let main = script(&p, "S.main");
    let brk = main
        .blocks
        .iter()
        .find(|b| matches!(b.ops.last(), Some(Op::SuspendClear(_))) && b.ops.len() == 1)
        .expect("the break's block");
    assert_eq!(brk.ops, vec![Op::SuspendClear(1)], "{main:#?}");
    let clears: Vec<&Op> = ops(main)
        .into_iter()
        .filter(|op| matches!(op, Op::SuspendClear(_)))
        .collect();
    assert_eq!(clears, vec![&Op::SuspendClear(1), &Op::SuspendClear(0)]);
}

/// Rewritten by leaf s0NPO7: a `break` in a `for` body was refused by
/// name; it lowers now (the scroller's `control` breaks out of its walk of
/// the lifts), restoring F1's saved base and jumping to the walk's end.
#[test]
fn a_break_in_a_for_body_restores_the_base_and_leaves_the_loop() {
    let text = "game P { target: dmg, edition: 1 }
var n: u8 = 0
actor W 8x8 {
  id: u8 = 0
}
pool ws: W[2]
scene S {
  spawn W in ws
  loop {
    for w in ws {
      n += 1
      break
    }
    yield
  }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let main = script(&p, "S.main");
    let done = main
        .blocks
        .iter()
        .find_map(|b| match b.term {
            Term::ForPool { done, .. } => Some(done),
            _ => None,
        })
        .expect("the walk");
    let brk = main
        .blocks
        .iter()
        .find(|b| b.ops.last() == Some(&Op::LeaveFor))
        .expect("the break's block");
    assert_eq!(brk.term, Term::Goto(done), "{main:#?}");
}

// F6: start values.

#[test]
fn an_enum_default_and_a_negative_start_fold() {
    let text = "game P { target: dmg, edition: 1 }
enum Mode { idle, run, jump }
let LO: i8 = -3
var lo: i8 = LO * 2
actor W 8x8 {
  mode: Mode = .jump
  every frame { lo +%= 1 }
}
scene S {
  spawn W
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.vars[0].start, -6);
    let mode = p.kinds[0].fields.iter().find(|f| f.name == "mode").unwrap();
    assert_eq!(mode.start, 2);
}

/// Leaf IH2f7A (actors65): a field default that does not fold, refused
/// by name before ("cannot fold"), is computed at the spawn by the kind's
/// defaults routine (ldh-lower field_defaults.rs; patterns.md Errata 254),
/// its image zero; the ROM's agreement is ldh-oracle's
/// lang_field_defaults.rs.
#[test]
fn a_start_value_from_a_var_is_computed_at_the_spawn() {
    let text = "game P { target: dmg, edition: 1 }
var a: u8 = 3
actor W 8x8 {
  c: u8 = a
  every frame { a = c }
}
scene S {
  spawn W
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    if checked.runnable().is_none() {
        // The checker refuses a default that reads a `var`: nothing to lower.
        return;
    }
    let p = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("refused: {e}"));
    let k = p.kinds.iter().position(|k| k.name == "W").expect("W");
    let r = p
        .defaults_of(lir::ScriptOwner::Kind(k))
        .expect("W's defaults routine");
    assert!(p.routines[r].name.contains("W defaults"));
    let c = p.kinds[k].fields.iter().find(|f| f.name == "c").expect("c");
    assert_eq!(c.start, 0, "its image holds zero");
}

// F9: one type at a compare and an arithmetic op.

fn compares(p: &lir::Program) -> Vec<(Operand, Operand)> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| match &b.term {
            Term::If {
                cond: Cond::Compare { a, b, .. },
                ..
            } => Some((a.clone(), b.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn integers_of_two_types_compare_in_the_type_holding_both() {
    let text = "game P { target: dmg, edition: 1 }
var a: i8 = -1
var b: u8 = 200
var c: u16 = 300
var out: u8 = 0
scene S {
  every frame {
    if a < b { out = 1 }
    if b < c { out = 2 }
    if a < 3 { out = 3 }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let tys: Vec<(Scalar, Scalar)> = compares(&p).iter().map(|(a, b)| (a.ty(), b.ty())).collect();
    assert_eq!(
        tys,
        // Leaf 37VvNc (review rv114 F3): an `i8` against a `u8` now
        // branches on the `i8`'s sign, then compares two `u8`s, in one byte
        // where the pattern table has rows; it widened both to `i16`. Its
        // second compare is in a block made after the first `if`'s join,
        // which holds the next `if`'s test, so it lists third.
        vec![
            (Scalar::I8, Scalar::I8),
            (Scalar::U16, Scalar::U16),
            (Scalar::U8, Scalar::U8),
            (Scalar::I8, Scalar::I8)
        ]
    );
    let casts: Vec<(Scalar, Scalar)> = ops(script(&p, "S.every frame"))
        .into_iter()
        .filter_map(|op| match op {
            Op::Cast { dst, src } => Some((src.ty(), dst.ty())),
            _ => None,
        })
        .collect();
    assert_eq!(casts, vec![(Scalar::U8, Scalar::U16)]);
}

/// Leaf Vr7Xgz changed this test's expectation: no type holds `u32` and a
/// signed integer, so the branch was refused; it now branches on the
/// signed side's sign, then compares two `u32`s, which needs no such type.
/// A compare whose value is stored, not branched on, has no such path and
/// is still refused.
#[test]
fn a_u32_compared_with_a_signed_integer_branches_on_the_sign() {
    let text = "game P { target: dmg, edition: 1 }
var a: i8 = -1
var b: u32 = 200
var out: u8 = 0
scene S {
  every frame {
    if a < b { out = 1 }
  }
  loop { yield }
}
start S
";
    let p = lower_text("p", text).unwrap_or_else(|e| panic!("{e}"));
    let tys: Vec<(Scalar, Scalar)> = compares(&p).iter().map(|(a, b)| (a.ty(), b.ty())).collect();
    assert_eq!(
        tys,
        vec![(Scalar::I8, Scalar::I8), (Scalar::U32, Scalar::U32)]
    );
}

#[test]
fn a_stored_u32_compare_with_a_signed_integer_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var a: i8 = -1
var b: u32 = 200
var out: bool = false
scene S {
  every frame {
    out = a < b
  }
  loop { yield }
}
start S
";
    refused(lower_text("p", text), "a meeting of i8 and u32");
}
