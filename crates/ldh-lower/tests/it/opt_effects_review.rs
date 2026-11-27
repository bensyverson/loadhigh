//! Review probes for ldh-opt's effect check (reviewer-effects). Each test
//! asserts what the check SHOULD do; a failing one is a finding.

use ldh_ir::lir::{Block, Cond, EmitVia, Op, Operand, Program, Term};
use ldh_opt::check_step;
use ldh_tables::Scalar::U8;

use crate::opt_support::*;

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

fn one(ops: Vec<Op>) -> Program {
    program(vec![block(ops, Term::Return)], vec![])
}

fn rewritten(before: &Program, after: Vec<Op>) -> Program {
    let mut p = before.clone();
    p.scripts[0].blocks[0].ops = after;
    p
}

/// F1: `x += 1; x += 1` -> `x += 1`. The first increment is not overwritten
/// (the second reads it) but reads are erased, so it is "a store a later
/// one overwrites", and the second one is what is kept.
#[test]
fn f1_one_of_two_increments_dropped_is_refused() {
    let x = abs(0xC000, U8);
    let inc = || add(x.clone(), x.clone(), imm(1, U8));
    let before = one(vec![inc(), inc()]);
    let after = rewritten(&before, vec![inc()]);
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: one increment lost"
    );
}

/// F1b: a store another store reads between is dropped: `x = 1; y = x; x = 2`
/// -> `y = x; x = 2` (y now differs).
#[test]
fn f1b_a_store_read_before_its_overwrite_dropped_is_refused() {
    let before = one(vec![
        copy(abs(0xC000, U8), imm(1, U8)),
        copy(abs(0xC010, U8), abs(0xC000, U8)),
        copy(abs(0xC000, U8), imm(2, U8)),
    ]);
    let after = rewritten(
        &before,
        vec![
            copy(abs(0xC010, U8), abs(0xC000, U8)),
            copy(abs(0xC000, U8), imm(2, U8)),
        ],
    );
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: y = x lost its x"
    );
}

/// F2: a loop's back edge retargeted: `head{emit1} body{emit2; goto head}`
/// becomes `body{emit2; goto body}`: emit1 now runs once, not every turn.
#[test]
fn f2_a_back_edge_retargeted_is_refused() {
    let blocks = |back: usize| {
        vec![
            block(vec![emit(1)], Term::Goto(1)),
            block(
                vec![emit(2)],
                Term::If {
                    cond: Cond::Truthy(abs(0xC000, U8)),
                    then: back,
                    otherwise: 2,
                },
            ),
            block(vec![], Term::Return),
        ]
    };
    let before = program(blocks(0), vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks = blocks(1);
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: loop head moved"
    );
}

/// F3: a branch narrowed to an arm with no reason (the test is unknown).
#[test]
fn f3_an_unknown_test_narrowed_is_refused() {
    let arms = |term: Term| {
        vec![
            block(vec![], term),
            block(vec![emit(1)], Term::Return),
            block(vec![emit(2)], Term::Return),
        ]
    };
    let before = program(
        arms(Term::If {
            cond: Cond::Truthy(abs(0xC000, U8)),
            then: 1,
            otherwise: 2,
        }),
        vec![],
    );
    let mut after = before.clone();
    after.scripts[0].blocks = arms(Term::Goto(1));
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: a live test lost its else"
    );
}

/// F4: pruning (2e905125) vs the stated allowance "a store overwritten
/// later in the run may vanish": `S; if 1 {S; emit1} else {emit2}` ->
/// `emit1` (narrowed by the known test, the first S gone as dead). Without
/// the prune the normal form accepts it; with it the check refuses. (The
/// probe's test was an unknown variable's; a narrowing needs a known one,
/// so it is the constant 1.)
#[test]
fn f4_a_store_overwritten_in_the_arm_may_vanish_with_the_narrowing() {
    let blocks: Vec<Block> = vec![
        block(
            vec![store(0xC000)],
            Term::If {
                cond: Cond::Truthy(imm(1, U8)),
                then: 1,
                otherwise: 2,
            },
        ),
        block(vec![store(0xC000), emit(1)], Term::Return),
        block(vec![emit(2)], Term::Return),
    ];
    let before = program(blocks, vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks[0].ops.clear();
    after.scripts[0].blocks[0].term = Term::Goto(1);
    check_step(&before, &after).unwrap_or_else(|v| panic!("refused: {v}"));
}

/// F5: stack depth. A long chain of diamonds (well inside the WORK cap)
/// on a default test thread.
#[test]
fn f5_a_long_script_does_not_overflow_the_stack() {
    let n = 700;
    let mut blocks = Vec::new();
    for i in 0..n {
        let head = 3 * i;
        blocks.push(block(
            vec![],
            Term::If {
                cond: Cond::Truthy(abs(0xC000, U8)),
                then: head + 1,
                otherwise: head + 2,
            },
        ));
        blocks.push(block(vec![store(0xC010)], Term::Goto(head + 3)));
        blocks.push(block(vec![store(0xC011)], Term::Goto(head + 3)));
    }
    blocks.push(block(vec![emit(1)], Term::Return));
    let before = program(blocks, vec![]);
    let after = before.clone();
    let c = check_step(&before, &after).unwrap_or_else(|v| panic!("{v}"));
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
}

/// The walk keeps its own stack: tens of thousands of blocks, well inside
/// the work cap, still run on a default test thread, and a lost store in
/// the last diamond is still found.
#[test]
fn a_very_long_script_is_checked_on_a_default_stack() {
    let n = 6000;
    let mut blocks = Vec::new();
    for i in 0..n {
        let head = 3 * i;
        blocks.push(block(
            vec![],
            Term::If {
                cond: Cond::Truthy(abs(0xC000, U8)),
                then: head + 1,
                otherwise: head + 2,
            },
        ));
        blocks.push(block(vec![store(0xC010)], Term::Goto(head + 3)));
        blocks.push(block(vec![store(0xC011)], Term::Goto(head + 3)));
    }
    blocks.push(block(vec![emit(1)], Term::Return));
    let before = program(blocks, vec![]);
    let c = check_step(&before, &before.clone()).unwrap_or_else(|v| panic!("{v}"));
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
    let mut after = before.clone();
    after.scripts[0].blocks[3 * (n - 1) + 1].ops.clear();
    assert!(check_step(&before, &after).is_err(), "a lost store");
}

/// The swap past a reader: `a = 1; b = a` as `b = a; a = 1`.
#[test]
fn g1_a_store_moved_past_the_store_that_reads_it_is_refused() {
    let before = one(vec![
        copy(abs(0xC000, U8), imm(1, U8)),
        copy(abs(0xC010, U8), abs(0xC000, U8)),
    ]);
    let after = rewritten(
        &before,
        vec![
            copy(abs(0xC010, U8), abs(0xC000, U8)),
            copy(abs(0xC000, U8), imm(1, U8)),
        ],
    );
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: b read a too early"
    );
}

/// A store moved past one that reads a place a pointer may reach.
#[test]
fn g2_a_store_moved_past_a_read_through_an_unknown_pointer_is_refused() {
    let through = Operand::Ind {
        ptr: 0xC200,
        offset: 0,
        ty: U8,
    };
    let before = one(vec![
        copy(abs(0xC000, U8), imm(1, U8)),
        copy(abs(0xC010, U8), through.clone()),
    ]);
    let after = rewritten(
        &before,
        vec![
            copy(abs(0xC010, U8), through),
            copy(abs(0xC000, U8), imm(1, U8)),
        ],
    );
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: the read may reach a"
    );
}

/// A sum of constants, merged as fold merges them, is accepted; the sum
/// it does not make is not.
#[test]
fn g3_two_sums_merge_into_their_total_and_no_other() {
    let x = abs(0xC000, U8);
    let inc = |k| add(x.clone(), x.clone(), imm(k, U8));
    let before = one(vec![inc(1), inc(2)]);
    check_step(&before, &rewritten(&before, vec![inc(3)])).unwrap_or_else(|v| panic!("{v}"));
    assert!(check_step(&before, &rewritten(&before, vec![inc(2)])).is_err());
    assert!(check_step(&before, &rewritten(&before, vec![inc(1), inc(1)])).is_err());
}

/// A constant then a sum on it, folded to the constant it makes.
#[test]
fn g4_a_constant_then_a_sum_on_it_fold_to_one_store() {
    let x = abs(0xC000, U8);
    let before = one(vec![
        copy(x.clone(), imm(1, U8)),
        add(x.clone(), x.clone(), imm(1, U8)),
    ]);
    check_step(&before, &rewritten(&before, vec![copy(x, imm(2, U8))]))
        .unwrap_or_else(|v| panic!("{v}"));
}

/// A read by an op that is no event (a copy into a temporary) is a read.
#[test]
fn g5_a_store_a_temporary_copy_reads_before_its_overwrite_is_kept() {
    let x = abs(0xC000, U8);
    let before = one(vec![
        copy(x.clone(), imm(1, U8)),
        copy(tmp(0, U8), x.clone()),
        copy(x.clone(), imm(2, U8)),
    ]);
    let after = rewritten(
        &before,
        vec![copy(tmp(0, U8), x.clone()), copy(x, imm(2, U8))],
    );
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: the temporary lost its x"
    );
}

/// The same read, in the block before the overwrite.
#[test]
fn g6_the_read_in_the_block_before_the_overwrite_counts_too() {
    let x = abs(0xC000, U8);
    let blocks = |first: bool| {
        let mut ops = vec![];
        if first {
            ops.push(copy(x.clone(), imm(1, U8)));
        }
        ops.push(copy(tmp(0, U8), x.clone()));
        vec![
            block(ops, Term::Goto(1)),
            block(vec![copy(x.clone(), imm(2, U8))], Term::Return),
        ]
    };
    let before = program(blocks(true), vec![]);
    let mut after = before.clone();
    after.scripts[0].blocks = blocks(false);
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: a read across the goto"
    );
}

/// A positional operand, an array's index, is a read of the place that
/// holds it, and the array it reads may be any state.
#[test]
fn g7_an_array_read_by_an_index_and_the_array_itself_are_reads() {
    let x = abs(0xC000, U8);
    let load = |index: Operand| Op::LoadAt {
        dst: tmp(0, U8),
        array: ldh_ir::lir::ArrayAt::Ram(0xC300),
        index,
    };
    let before = one(vec![
        copy(x.clone(), imm(1, U8)),
        load(x.clone()),
        copy(x.clone(), imm(2, U8)),
    ]);
    let after = rewritten(&before, vec![load(x.clone()), copy(x.clone(), imm(2, U8))]);
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: the index lost its x"
    );
    // An index elsewhere still reads the array, which may hold the place.
    let before = one(vec![
        copy(abs(0xC300, U8), imm(1, U8)),
        load(imm(0, U8)),
        copy(abs(0xC300, U8), imm(2, U8)),
    ]);
    let after = rewritten(
        &before,
        vec![load(imm(0, U8)), copy(abs(0xC300, U8), imm(2, U8))],
    );
    assert!(
        check_step(&before, &after).is_err(),
        "accepted: the load lost its array"
    );
}

/// Stores a read does not touch may still be dropped when overwritten, and
/// swapped when apart.
#[test]
fn g8_stores_no_read_touches_still_drop_and_swap() {
    let x = abs(0xC000, U8);
    let before = one(vec![
        copy(x.clone(), imm(1, U8)),
        copy(abs(0xC010, U8), imm(5, U8)),
        copy(x.clone(), imm(2, U8)),
    ]);
    let after = rewritten(
        &before,
        vec![copy(abs(0xC010, U8), imm(5, U8)), copy(x, imm(2, U8))],
    );
    check_step(&before, &after).unwrap_or_else(|v| panic!("{v}"));
}

/// A loop retargeted past a call that inlining makes into blocks of its
/// own still closes where it did: the callee's loop head is renumbered.
#[test]
fn g9_a_loop_in_an_inlined_callee_closes_where_it_did() {
    let looped = routine(
        "looped",
        vec![
            block(vec![emit(1)], Term::Goto(1)),
            block(
                vec![emit(2)],
                Term::If {
                    cond: Cond::Truthy(abs(0xC000, U8)),
                    then: 0,
                    otherwise: 2,
                },
            ),
            block(vec![], Term::Return),
        ],
        0xC100,
        4,
    );
    let mut p = program(
        vec![block(vec![call(0, 0), emit(3)], Term::Return)],
        vec![looped],
    );
    ldh_opt::optimize_checked(&mut p, &ldh_opt::Passes::only(&[ldh_opt::Pass::Inline]))
        .unwrap_or_else(|v| panic!("{v}"));
}

fn _unused(_: Operand) {}
