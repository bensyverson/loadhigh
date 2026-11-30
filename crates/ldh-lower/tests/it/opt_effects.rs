//! ldh-opt's effect check (effects.rs): the passes keep every effect, in
//! its order. Each class of change the check must refuse is made by
//! hand to a program that has the effect (a toy wrong pass), and each
//! thing a pass legitimately does to effects is run through the real
//! pass and accepted.

use ldh_ir::lir::{Block, EmitVia, Op, Operand, Program, Routine, Term};
use ldh_opt::{Checked, Pass, Passes, Violation, check_pass, check_step, optimize_checked};
use ldh_tables::Scalar::{U8, U16};

use crate::opt_support::*;

/// A store of 1 to the byte at `address`: a store to state.
fn store(address: u16) -> Op {
    copy(abs(address, U8), imm(1, U8))
}

fn emit(event: usize) -> Op {
    Op::Emit {
        event,
        via: EmitVia::Vector,
        live_temps: 0,
        tear: false,
    }
}

/// A store through the pointer at `$C200`, which no fact resolves.
fn store_through() -> Op {
    copy(
        Operand::Ind {
            ptr: 0xC200,
            offset: 0,
            ty: U8,
        },
        imm(1, U8),
    )
}

/// A routine that emits event 7 and stores to `$C030`.
fn effectful() -> Routine {
    routine(
        "effectful",
        vec![block(vec![emit(7), store(0xC030)], Term::Return)],
        0xC100,
        4,
    )
}

fn one(ops: Vec<Op>) -> Program {
    program(vec![block(ops, Term::Return)], vec![])
}

/// `ops` as the program's one block, with the effectful routine.
fn calling(ops: Vec<Op>) -> Program {
    program(vec![block(ops, Term::Return)], vec![effectful()])
}

/// `before` with its script's one block's ops replaced by `after`.
fn rewritten(before: &Program, after: Vec<Op>) -> Program {
    let mut p = before.clone();
    p.scripts[0].blocks[0].ops = after;
    p
}

/// The check refuses `after` as what `before` becomes.
#[track_caller]
fn refused(before: &Program, after: &Program) -> Violation {
    check_step(before, after).expect_err("the check must refuse a changed effect")
}

#[track_caller]
fn accepted(before: &Program, after: &Program) -> Checked {
    check_step(before, after).unwrap_or_else(|v| panic!("{v}"))
}

// A change a pass must not make.

#[test]
fn two_stores_to_state_swapped_around_an_emit_are_refused() {
    let before = one(vec![store(0xC000), emit(1), store(0xC010)]);
    let after = rewritten(&before, vec![store(0xC010), emit(1), store(0xC000)]);
    let v = refused(&before, &after);
    assert_eq!(v.unit, "script `Level.main`");
    assert_eq!(v.block, Some(0));
    assert!(v.what.contains("after 0 matching events"), "{v}");
}

#[test]
fn two_stores_that_may_reach_one_place_swapped_are_refused() {
    let before = one(vec![store(0xC000), store_through()]);
    let after = rewritten(&before, vec![store_through(), store(0xC000)]);
    refused(&before, &after);
}

#[test]
fn a_store_moved_across_an_emit_is_refused() {
    let before = one(vec![store(0xC000), emit(1)]);
    let after = rewritten(&before, vec![emit(1), store(0xC000)]);
    refused(&before, &after);
}

#[test]
fn a_store_moved_across_a_call_is_refused() {
    let before = calling(vec![store(0xC000), call(0, 0), store(0xC010)]);
    let after = rewritten(&before, vec![call(0, 0), store(0xC000), store(0xC010)]);
    let v = refused(&before, &after);
    assert!(v.what.contains("Emit"), "{v}");
}

#[test]
fn a_dropped_call_is_refused() {
    let before = calling(vec![store(0xC000), call(0, 0)]);
    let after = rewritten(&before, vec![store(0xC000)]);
    refused(&before, &after);
}

#[test]
fn a_dropped_emit_is_refused() {
    let before = one(vec![emit(1), store(0xC000)]);
    let after = rewritten(&before, vec![store(0xC000)]);
    refused(&before, &after);
}

#[test]
fn a_dropped_store_to_state_is_refused() {
    let before = one(vec![store(0xC000), store(0xC010)]);
    let after = rewritten(&before, vec![store(0xC000)]);
    refused(&before, &after);
}

#[test]
fn an_added_effect_is_refused() {
    let before = one(vec![store(0xC000)]);
    let after = rewritten(&before, vec![store(0xC000), Op::Play(1)]);
    refused(&before, &after);
}

#[test]
fn a_store_moved_to_another_place_is_refused() {
    let before = one(vec![store(0xC000)]);
    let after = rewritten(&before, vec![store(0xC001)]);
    refused(&before, &after);
}

#[test]
fn two_emits_swapped_are_refused() {
    let before = one(vec![emit(1), emit(2)]);
    let after = rewritten(&before, vec![emit(2), emit(1)]);
    refused(&before, &after);
}

#[test]
fn a_dropped_random_draw_spawn_or_queue_write_is_refused() {
    let rand = Op::Rand {
        dst: tmp(0, U8),
        lo: 0,
        hi: 9,
        stream: None,
    };
    let queued = Op::FillRows {
        address: 0x9800,
        length: 4,
        rows: 1,
        allow_tear: false,
    };
    let spawn = Op::Spawn {
        kind: 0,
        group: 0,
        args: vec![(0, imm(1, U8))],
        ok: None,
        at: None,
        live_temps: None,
    };
    for op in [rand, queued, spawn] {
        let before = one(vec![op, store(0xC000)]);
        let after = rewritten(&before, vec![store(0xC000)]);
        refused(&before, &after);
    }
}

#[test]
fn an_effect_moved_across_a_wait_is_refused() {
    // Block 1 is where the wait resumes: an emit moved from it into the
    // block before the wait runs a tick early.
    let blocks = |first: Vec<Op>, second: Vec<Op>| {
        vec![
            block(first, Term::Yield { resume: 1 }),
            block(second, Term::Return),
        ]
    };
    let before = program(blocks(vec![store(0xC000)], vec![emit(1)]), vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks = blocks(vec![store(0xC000), emit(1)], vec![]);
    let v = refused(&before, &after);
    assert_eq!(v.block, Some(0));
}

#[test]
fn an_effect_dropped_from_one_arm_of_a_branch_is_refused() {
    let arms = |then: Vec<Op>| {
        vec![
            block(
                vec![],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(abs(0xC000, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(then, Term::Return),
            block(vec![emit(2)], Term::Return),
        ]
    };
    let before = program(arms(vec![emit(1)]), vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks = arms(vec![]);
    refused(&before, &after);
}

#[test]
fn a_routine_dropped_while_a_call_names_it_is_refused() {
    let before = calling(vec![call(0, 0)]);
    let mut after = before.clone();
    after.routines.clear();
    let v = refused(&before, &after);
    assert!(v.what.contains("call"), "{v}");
}

#[test]
fn a_toy_pass_is_named_by_check_pass() {
    let mut p = one(vec![emit(1), emit(2)]);
    let v = check_pass(&mut p, |p| p.scripts[0].blocks[0].ops.reverse()).unwrap_err();
    assert_eq!(v.step, None);
}

// What a pass may do.

#[test]
fn an_unchanged_program_is_accepted() {
    let p = calling(vec![store(0xC000), call(0, 0), emit(3)]);
    let c = accepted(&p, &p.clone());
    assert!(c.units >= 2 && c.skipped.is_empty());
}

#[test]
fn values_and_temporaries_may_change() {
    let before = one(vec![
        copy(tmp(0, U8), imm(1, U8)),
        copy(abs(0xC000, U8), tmp(0, U8)),
    ]);
    let after = rewritten(&before, vec![copy(abs(0xC000, U8), imm(1, U8))]);
    accepted(&before, &after);
}

#[test]
fn adjacent_stores_to_bytes_apart_may_swap() {
    let before = one(vec![store(0xC000), store(0xC010)]);
    let after = rewritten(&before, vec![store(0xC010), store(0xC000)]);
    accepted(&before, &after);
}

#[test]
fn a_store_a_later_one_in_the_run_overwrites_may_repeat() {
    // `x = t; x += 1` computed in place is two stores of x where there
    // was one (live.rs's coalescing): nothing lies between to see it.
    let before = one(vec![store(0xC000), emit(1)]);
    let after = rewritten(&before, vec![store(0xC000), store(0xC000), emit(1)]);
    accepted(&before, &after);
}

#[test]
fn a_store_is_not_repeated_across_an_emit() {
    let before = one(vec![store(0xC000), emit(1)]);
    let after = rewritten(&before, vec![store(0xC000), emit(1), store(0xC000)]);
    refused(&before, &after);
}

/// A script of one test, `cond`, over two arms that emit 1 and 2.
fn two_arms(cond: ldh_ir::lir::Cond) -> Program {
    program(
        vec![
            block(
                vec![],
                Term::If {
                    cond,
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![emit(1)], Term::Return),
            block(vec![emit(2)], Term::Return),
        ],
        vec![],
    )
}

// A branch narrows only to the arm fold takes: a narrowing of a test fold
// does not know (an earlier version of this test narrowed `Truthy` of a
// variable) is a lost path, so the test is a constant here.

#[test]
fn a_branch_may_narrow_to_the_arm_its_known_test_takes() {
    let before = two_arms(ldh_ir::lir::Cond::Truthy(imm(0, U8)));
    let mut after = before.clone();
    after.scripts[0].blocks[0].term = Term::Goto(2);
    accepted(&before, &after);
}

#[test]
fn a_branch_may_not_narrow_to_the_arm_its_known_test_does_not_take() {
    let before = two_arms(ldh_ir::lir::Cond::Truthy(imm(0, U8)));
    let mut after = before.clone();
    after.scripts[0].blocks[0].term = Term::Goto(1);
    refused(&before, &after);
}

#[test]
fn a_branch_whose_test_is_known_from_the_blocks_own_stores_may_narrow() {
    let before = program(
        vec![
            block(
                vec![copy(tmp(0, U8), imm(1, U8))],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(tmp(0, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![emit(1)], Term::Return),
            block(vec![emit(2)], Term::Return),
        ],
        vec![],
    );
    let mut after = before.clone();
    after.scripts[0].blocks[0].term = Term::Goto(1);
    accepted(&before, &after);
}

#[test]
fn a_branch_may_not_narrow_when_nothing_shows_its_test() {
    let before = two_arms(ldh_ir::lir::Cond::Truthy(abs(0xC000, U8)));
    for arm in [1, 2] {
        let mut after = before.clone();
        after.scripts[0].blocks[0].term = Term::Goto(arm);
        refused(&before, &after);
    }
}

fn all_passes(p: &mut Program) -> Checked {
    optimize_checked(p, &Passes::all()).unwrap_or_else(|v| panic!("{v}"))
}

#[test]
fn inlining_a_call_keeps_the_callees_effects_in_place() {
    let mut p = calling(vec![store(0xC000), call(0, 0), store(0xC010)]);
    let c =
        optimize_checked(&mut p, &Passes::only(&[Pass::Inline])).unwrap_or_else(|v| panic!("{v}"));
    assert!(p.routines.is_empty(), "the call was inlined and dropped");
    assert!(c.steps >= 2);
}

#[test]
fn a_multi_block_callee_inlined_keeps_its_effects() {
    let callee = routine(
        "branchy",
        vec![
            block(
                vec![emit(5)],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(abs(0xC100, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![store(0xC030)], Term::Return),
            block(vec![], Term::Return),
        ],
        0xC100,
        4,
    );
    let mut p = program(
        vec![block(vec![call(0, 0), emit(6)], Term::Return)],
        vec![callee],
    );
    optimize_checked(&mut p, &Passes::only(&[Pass::Inline])).unwrap_or_else(|v| panic!("{v}"));
    assert!(p.routines.is_empty());
    assert!(
        p.scripts[0].blocks.len() > 1,
        "the callee's blocks were appended"
    );
}

#[test]
fn absolute_renames_a_field_at_a_fixed_base_to_its_address() {
    let field = |offset| Operand::Base { offset, ty: U8 };
    let mut p = one(vec![copy(field(2), imm(1, U8)), emit(1)]);
    optimize_checked(&mut p, &Passes::only(&[Pass::Absolute])).unwrap_or_else(|v| panic!("{v}"));
    assert!(matches!(
        script_ops(&p)[0],
        Op::Copy {
            dst: Operand::Abs { .. },
            ..
        }
    ));
}

#[test]
fn absolute_renaming_to_the_wrong_address_is_refused() {
    let field = Operand::Base { offset: 2, ty: U8 };
    let mut p = one(vec![copy(field, imm(1, U8))]);
    let v = check_pass(&mut p, |p| {
        ldh_opt::optimize(p, &Passes::only(&[Pass::Absolute]));
        let Op::Copy { dst, .. } = &mut p.scripts[0].blocks[0].ops[0] else {
            unreachable!()
        };
        if let Operand::Abs { address, .. } = dst {
            *address += 1;
        }
    })
    .unwrap_err();
    assert_eq!(v.unit, "script `Level.main`");
}

#[test]
fn specialize_renames_a_store_through_a_known_pointer_to_the_place() {
    let ind = Operand::Ind {
        ptr: 0xC110,
        offset: 0,
        ty: U8,
    };
    let callee = routine(
        "inner",
        vec![block(vec![copy(ind, imm(1, U8))], Term::Return)],
        0xC110,
        4,
    );
    let mut p = program(
        vec![block(
            vec![
                Op::Addr {
                    dst: 0xC110,
                    of: abs(0xC104, U8),
                },
                call(0, 0),
            ],
            Term::Return,
        )],
        vec![callee],
    );
    optimize_checked(&mut p, &Passes::only(&[Pass::Specialize])).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![copy(abs(0xC104, U8), imm(1, U8))]
    );
}

#[test]
fn forward_reads_a_store_through_an_address_just_taken_as_the_place() {
    let ind = Operand::Ind {
        ptr: 0xC110,
        offset: 1,
        ty: U8,
    };
    let mut p = one(vec![
        Op::Addr {
            dst: 0xC110,
            of: abs(0xC104, U8),
        },
        copy(ind, imm(1, U8)),
        emit(1),
    ]);
    optimize_checked(&mut p, &Passes::only(&[Pass::Forward])).unwrap_or_else(|v| panic!("{v}"));
    assert!(script_ops(&p).contains(&copy(abs(0xC105, U8), imm(1, U8))));
}

#[test]
fn fold_replaces_a_known_test_by_its_arm() {
    let mut p = program(
        vec![
            block(
                vec![copy(tmp(0, U8), imm(1, U8))],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(tmp(0, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![emit(1)], Term::Return),
            block(vec![emit(2)], Term::Return),
        ],
        vec![],
    );
    optimize_checked(&mut p, &Passes::only(&[Pass::Fold])).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(p.scripts[0].blocks[0].term, Term::Goto(1));
}

#[test]
fn fold_reassociating_a_chain_may_swap_the_stores_it_ends_with() {
    // `a += 1; b = a + 2` becomes `b = a + 3` then `a += 1` (06 Revision
    // 610): two stores to bytes apart.
    let a = abs(0xC000, U16);
    let b = abs(0xC010, U16);
    let add = |dst: Operand, x: Operand, k| Op::Bin {
        op: ldh_ir::lir::Arith::Add,
        dst,
        a: x,
        b: imm(k, U16),
    };
    let mut p = one(vec![
        add(a.clone(), a.clone(), 1),
        add(b.clone(), a.clone(), 2),
    ]);
    optimize_checked(&mut p, &Passes::only(&[Pass::Fold])).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(
        script_ops(&p),
        vec![add(b, a.clone(), 3), add(a.clone(), a, 1)]
    );
}

#[test]
fn every_pass_together_keeps_a_program_with_calls_branches_and_waits() {
    let callee = routine(
        "twice",
        vec![block(
            vec![
                copy(abs(0xC102, U8), abs(0xC100, U8)),
                copy(abs(0xC040, U8), abs(0xC102, U8)),
                emit(4),
            ],
            Term::Return,
        )],
        0xC100,
        4,
    );
    let blocks: Vec<Block> = vec![
        block(
            vec![
                copy(abs(0xC100, U8), imm(3, U8)),
                call(0, 0),
                copy(tmp(0, U8), imm(0, U8)),
            ],
            Term::If {
                cond: ldh_ir::lir::Cond::Truthy(tmp(0, U8)),
                then: 1,
                otherwise: 2,
            },
        ),
        block(vec![emit(8)], Term::Yield { resume: 2 }),
        block(vec![store(0xC050)], Term::Return),
    ];
    let mut p = program(blocks, vec![callee]);
    let c = all_passes(&mut p);
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
}

#[test]
fn fold_taking_a_loops_first_test_keeps_the_loops_effects() {
    // `i = 0; if i <= 129 { loop: sum += a[i]; if i == 129 { done } i += 1 }`:
    // folding knows the first test, so the first pass takes the body.
    use ldh_ir::lir::{Compare, Cond};
    let sum = abs(0xC204, U16);
    let i = abs(0xC208, U8);
    let blocks = vec![
        block(vec![], Term::Goto(1)),
        block(
            vec![copy(sum.clone(), imm(0, U16)), copy(i.clone(), imm(0, U8))],
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Le,
                    a: i.clone(),
                    b: imm(129, U8),
                },
                then: 2,
                otherwise: 4,
            },
        ),
        block(
            vec![
                Op::LoadAt {
                    dst: abs(0xC206, U16),
                    array: ldh_ir::lir::ArrayAt::Ram(0xC100),
                    index: i.clone(),
                },
                add(sum.clone(), sum, abs(0xC206, U16)),
            ],
            Term::Goto(3),
        ),
        block(
            vec![],
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Eq,
                    a: i.clone(),
                    b: imm(129, U8),
                },
                then: 4,
                otherwise: 5,
            },
        ),
        block(vec![], Term::Goto(6)),
        block(vec![add(i.clone(), i, imm(1, U8))], Term::Goto(2)),
        block(vec![], Term::Return),
    ];
    // The index lives in a routine's private frame, so folding knows it.
    let walk = routine("walk", vec![block(vec![], Term::Return)], 0xC206, 3);
    let mut p = program(blocks, vec![walk]);
    optimize_checked(&mut p, &Passes::only(&[Pass::Fold])).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(
        p.scripts[0].blocks[1].term,
        Term::Goto(2),
        "folding took the first test"
    );
}

// The check's cost grows with the program, not with its paths.

/// `n` diamonds in a row, each storing to state in both arms (the arms
/// store different places), then a return: `2^n` paths, `3n + 1` blocks.
fn diamonds(n: usize) -> Vec<Block> {
    let mut blocks = Vec::new();
    for i in 0..n {
        let head = 3 * i;
        blocks.push(block(
            vec![],
            Term::If {
                cond: ldh_ir::lir::Cond::Truthy(abs(0xC000, U8)),
                then: head + 1,
                otherwise: head + 2,
            },
        ));
        blocks.push(block(vec![store(0xC010 + i as u16)], goto(head + 3)));
        blocks.push(block(vec![store(0xC090 + i as u16)], goto(head + 3)));
    }
    blocks.push(block(vec![emit(1)], Term::Return));
    blocks
}

/// `block`'s test made the constant `value`.
fn set_test(block: &mut Block, value: i64) {
    let Term::If { cond, .. } = &mut block.term else {
        panic!("a test");
    };
    *cond = ldh_ir::lir::Cond::Truthy(imm(value, U8));
}

#[test]
fn many_diamonds_in_a_script_are_checked_in_the_size_of_the_program() {
    let mut before = program(diamonds(60), vec![]);
    // The last diamond's test is a constant, and it narrows to its first
    // arm.
    set_test(&mut before.scripts[0].blocks[3 * 59], 1);
    let mut after = before.clone();
    after.scripts[0].blocks[3 * 59].term = Term::Goto(3 * 59 + 1);
    let c = accepted(&before, &after);
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
}

#[test]
fn many_diamonds_in_a_routine_called_many_times_are_checked_in_the_size_of_the_program() {
    let callee = routine("diamonds", diamonds(40), 0xC100, 4);
    let calls = |n: usize| {
        let mut blocks = Vec::new();
        for i in 0..n {
            // Each call returns to a different place in the script.
            blocks.push(block(
                vec![call(0, 0), store(0xC200 + i as u16)],
                goto(i + 1),
            ));
        }
        blocks.push(block(vec![], Term::Return));
        blocks
    };
    let mut before = program(calls(30), vec![callee]);
    // The callee's first test is a constant false, and narrows to its
    // second arm.
    set_test(&mut before.routines[0].blocks[0], 0);
    let mut after = before.clone();
    after.routines[0].blocks[0].term = Term::Goto(2);
    let c = accepted(&before, &after);
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
}

#[test]
fn a_dropped_store_in_the_last_of_many_diamonds_is_still_refused() {
    let before = program(diamonds(60), vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks[3 * 59 + 1].ops.clear();
    refused(&before, &after);
}

/// A test fold decides in a loop whose other way round runs through a
/// `for` over a pool: folding it leaves the walk no cycle there, so the arm
/// it removed must not be what marks the jump back before the pass. An
/// effect dropped from the same loop is still refused.
#[test]
fn a_fold_that_removes_the_only_walked_way_round_a_loop_is_accepted() {
    let source = r"game G { target: dmg, edition: 1 }
var n: u8 = 0
actor T 8x8 {}
pool ts: T[2]
scene S {
  spawn T() in ts
  for i1 in 0..2 {
    for e4 in [i1, 5, n] {
      guard let g5 = ts.first else { continue }
    }
  }
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check("g.ldh", source)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    let before = ldh_lower::lower(&checked).expect("lowers");
    let mut after = before.clone();
    optimize_checked(&mut after, &Passes::all()).unwrap_or_else(|v| panic!("{v}"));

    let mut dropped = before.clone();
    ldh_opt::optimize(&mut dropped, &Passes::only(&[Pass::Fold]));
    let main = (dropped.scripts.iter_mut())
        .find(|s| s.name == "S.main")
        .expect("the scene's script");
    let stored = (main.blocks.iter_mut())
        .find(|b| {
            matches!(
                b.ops.first(),
                Some(Op::Copy {
                    dst: Operand::Abs { .. },
                    ..
                })
            )
        })
        .expect("the array's stores");
    stored.ops.remove(0);
    assert!(check_step(&before, &dropped).is_err());
}
