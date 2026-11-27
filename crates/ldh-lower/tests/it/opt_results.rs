//! ldh-opt's `forward` pass on a routine's returned value (leaf U5nNAn):
//! a callee writes its result straight into the place its one caller
//! copies it to, and a routine builds a local it returns in the place it
//! returns it in; and where either would change what some read sees, the
//! copy stays: a callee called twice, a callee or its callee that reads
//! the destination, a result copied twice, a read of the destination
//! between the call and the copy, a result some path leaves unwritten, a
//! destination whose address is taken, a local read before it is written,
//! and a routine with two `return`s.

use ldh_ir::lir::{Cond, Op, Program, Term};
use ldh_opt::{Pass, Passes, optimize_checked};
use ldh_tables::Scalar::U8;

use crate::opt_support::*;

/// Forwarding alone, with the effect check run on each step.
fn forward(p: &mut Program) {
    optimize_checked(p, &Passes::only(&[Pass::Forward])).unwrap_or_else(|v| panic!("{v}"));
}

fn if_var(then: usize, otherwise: usize) -> Term {
    Term::If {
        cond: Cond::Truthy(abs(0xC000, U8)),
        then,
        otherwise,
    }
}

/// `outer` (routine 0, frame $C100) and `inner` (routine 1, frame $C120),
/// the script calling `outer` and storing its two-byte result to state.
fn chain(outer: Vec<ldh_ir::lir::Block>, inner: Vec<ldh_ir::lir::Block>) -> Program {
    program(
        vec![block(
            vec![
                call(0, 0),
                copy(abs(0xC010, U8), abs(0xC100, U8)),
                copy(abs(0xC011, U8), abs(0xC101, U8)),
            ],
            Term::Return,
        )],
        vec![
            routine("outer", outer, 0xC100, 8),
            routine("inner", inner, 0xC120, 8),
        ],
    )
}

fn ops(p: &Program, r: usize) -> Vec<Vec<Op>> {
    p.routines[r].blocks.iter().map(|b| b.ops.clone()).collect()
}

#[test]
fn a_returned_record_is_written_into_its_one_callers_destination() {
    // outer: `return inner()`, its two fields copied from inner's `ret`.
    let mut p = chain(
        vec![block(
            vec![
                call(1, 0),
                copy(abs(0xC100, U8), abs(0xC120, U8)),
                copy(abs(0xC101, U8), abs(0xC121, U8)),
            ],
            Term::Return,
        )],
        vec![block(
            vec![
                copy(abs(0xC120, U8), abs(0xC000, U8)),
                copy(abs(0xC121, U8), imm(3, U8)),
            ],
            Term::Return,
        )],
    );
    forward(&mut p);
    assert_eq!(ops(&p, 0), vec![vec![call(1, 0)]]);
    assert_eq!(
        ops(&p, 1),
        vec![vec![
            copy(abs(0xC100, U8), abs(0xC000, U8)),
            copy(abs(0xC101, U8), imm(3, U8)),
        ]]
    );
}

#[test]
fn a_local_built_across_blocks_is_built_where_it_is_returned() {
    // inner: `var h = 0; if n { h = 1 }; return h`.
    let mut p = program(
        vec![block(
            vec![call(0, 0), copy(abs(0xC010, U8), abs(0xC120, U8))],
            Term::Return,
        )],
        vec![routine(
            "inner",
            vec![
                block(vec![copy(abs(0xC124, U8), imm(0, U8))], if_var(1, 2)),
                block(vec![copy(abs(0xC124, U8), imm(1, U8))], goto(2)),
                block(vec![copy(abs(0xC120, U8), abs(0xC124, U8))], Term::Return),
            ],
            0xC120,
            8,
        )],
    );
    forward(&mut p);
    assert_eq!(
        ops(&p, 0),
        vec![
            vec![copy(abs(0xC120, U8), imm(0, U8))],
            vec![copy(abs(0xC120, U8), imm(1, U8))],
            vec![],
        ]
    );
}

#[test]
fn std_platformers_chain_builds_the_hit_where_the_caller_reads_it() {
    // touch's `hit`, built across its loop, then step's `var hit =
    // touch(..)` with `hit.ground = landed` set before `return hit`.
    let mut p = chain(
        vec![block(
            vec![
                copy(abs(0xC104, U8), abs(0xC001, U8)),
                call(1, 0),
                copy(abs(0xC100, U8), abs(0xC104, U8)),
                copy(abs(0xC101, U8), abs(0xC121, U8)),
            ],
            Term::Return,
        )],
        vec![
            block(vec![copy(abs(0xC125, U8), imm(0, U8))], goto(1)),
            block(vec![], if_var(2, 3)),
            block(vec![copy(abs(0xC125, U8), imm(1, U8))], goto(1)),
            block(vec![copy(abs(0xC121, U8), abs(0xC125, U8))], Term::Return),
        ],
    );
    forward(&mut p);
    assert_eq!(
        ops(&p, 0),
        vec![vec![copy(abs(0xC100, U8), abs(0xC001, U8)), call(1, 0)]]
    );
    assert_eq!(
        ops(&p, 1),
        vec![
            vec![copy(abs(0xC101, U8), imm(0, U8))],
            vec![],
            vec![copy(abs(0xC101, U8), imm(1, U8))],
            vec![],
        ]
    );
}

#[test]
fn a_destination_passed_by_value_to_the_callee_takes_its_result() {
    // outer: `v = inner(v)` in a loop, v passed by value (copied into
    // inner's $C126), then v stored to state: inner reads its own copy,
    // so writing v as it computes is what the copy after it did.
    let mut p = chain(
        vec![
            block(vec![copy(abs(0xC104, U8), imm(0, U8))], goto(1)),
            block(
                vec![
                    copy(abs(0xC126, U8), abs(0xC104, U8)),
                    call(1, 0),
                    copy(abs(0xC104, U8), abs(0xC120, U8)),
                ],
                if_var(1, 2),
            ),
            block(vec![copy(abs(0xC012, U8), abs(0xC104, U8))], Term::Return),
        ],
        vec![block(
            vec![add(abs(0xC120, U8), abs(0xC126, U8), imm(1, U8))],
            Term::Return,
        )],
    );
    forward(&mut p);
    assert_eq!(
        ops(&p, 1),
        vec![vec![add(abs(0xC104, U8), abs(0xC126, U8), imm(1, U8))]]
    );
    assert_eq!(
        ops(&p, 0)[1],
        vec![copy(abs(0xC126, U8), abs(0xC104, U8)), call(1, 0)]
    );
}

/// After forwarding, routine `r` still has `op`: the store the rewrite
/// would rename or remove.
fn keeps(r: usize, op: Op, mut p: Program) {
    forward(&mut p);
    let all: Vec<Op> = ops(&p, r).concat();
    assert!(all.contains(&op), "{op:?} is gone: {all:?}");
}

fn inner_returning_three() -> Vec<ldh_ir::lir::Block> {
    vec![block(
        vec![
            copy(abs(0xC120, U8), imm(3, U8)),
            copy(abs(0xC121, U8), abs(0xC000, U8)),
        ],
        Term::Return,
    )]
}

#[test]
fn a_callee_called_twice_keeps_its_own_result() {
    keeps(
        1,
        copy(abs(0xC120, U8), imm(3, U8)),
        chain(
            vec![block(
                vec![
                    call(1, 0),
                    copy(abs(0xC100, U8), abs(0xC120, U8)),
                    call(1, 0),
                    copy(abs(0xC101, U8), abs(0xC121, U8)),
                ],
                Term::Return,
            )],
            inner_returning_three(),
        ),
    );
}

#[test]
fn a_callee_that_reads_the_destination_keeps_its_own_result() {
    // inner reads outer's $C100 (as specialization can name a caller's
    // local) after writing its first field: written there, it would read
    // its own result.
    keeps(
        1,
        copy(abs(0xC120, U8), imm(1, U8)),
        chain(
            vec![block(
                vec![
                    call(1, 0),
                    copy(abs(0xC100, U8), abs(0xC120, U8)),
                    copy(abs(0xC101, U8), abs(0xC121, U8)),
                ],
                Term::Return,
            )],
            vec![block(
                vec![
                    copy(abs(0xC120, U8), imm(1, U8)),
                    copy(abs(0xC121, U8), abs(0xC100, U8)),
                ],
                Term::Return,
            )],
        ),
    );
}

#[test]
fn a_result_copied_twice_keeps_its_place() {
    keeps(
        1,
        copy(abs(0xC120, U8), abs(0xC000, U8)),
        chain(
            vec![block(
                vec![
                    call(1, 0),
                    copy(abs(0xC100, U8), abs(0xC120, U8)),
                    copy(abs(0xC104, U8), abs(0xC120, U8)),
                    copy(abs(0xC101, U8), abs(0xC104, U8)),
                ],
                Term::Return,
            )],
            vec![block(
                vec![copy(abs(0xC120, U8), abs(0xC000, U8))],
                Term::Return,
            )],
        ),
    );
}

#[test]
fn a_read_of_the_destination_between_the_call_and_the_copy_keeps_it() {
    keeps(
        1,
        copy(abs(0xC120, U8), imm(3, U8)),
        chain(
            vec![block(
                vec![
                    call(1, 0),
                    copy(abs(0xC012, U8), abs(0xC100, U8)),
                    copy(abs(0xC100, U8), abs(0xC120, U8)),
                    copy(abs(0xC101, U8), abs(0xC121, U8)),
                ],
                Term::Return,
            )],
            inner_returning_three(),
        ),
    );
}

#[test]
fn a_result_some_path_leaves_unwritten_keeps_its_place() {
    // On the path that skips the store, the copy takes the result the last
    // call left; the destination itself would keep its own old value.
    keeps(
        1,
        copy(abs(0xC120, U8), imm(1, U8)),
        chain(
            vec![block(
                vec![call(1, 0), copy(abs(0xC100, U8), abs(0xC120, U8))],
                Term::Return,
            )],
            vec![
                block(vec![], if_var(1, 2)),
                block(vec![copy(abs(0xC120, U8), imm(1, U8))], goto(2)),
                block(vec![], Term::Return),
            ],
        ),
    );
}

#[test]
fn a_destination_whose_address_the_callee_reads_keeps_the_copy() {
    // outer: `v = inner(&v)`: inner reads v through the pointer at $C126
    // after writing its first field, so written in v that read would see
    // the result. v goes to state in the next block.
    let mut p = chain(
        vec![
            block(
                vec![
                    copy(abs(0xC104, U8), abs(0xC000, U8)),
                    Op::Addr {
                        dst: 0xC126,
                        of: abs(0xC104, U8),
                    },
                    call(1, 0),
                    copy(abs(0xC104, U8), abs(0xC120, U8)),
                ],
                goto(1),
            ),
            block(vec![copy(abs(0xC012, U8), abs(0xC104, U8))], Term::Return),
        ],
        vec![block(
            vec![
                copy(abs(0xC120, U8), imm(7, U8)),
                add(
                    abs(0xC121, U8),
                    ldh_ir::lir::Operand::Ind {
                        ptr: 0xC126,
                        offset: 0,
                        ty: U8,
                    },
                    imm(1, U8),
                ),
            ],
            Term::Return,
        )],
    );
    forward(&mut p);
    assert!(
        ops(&p, 0)[0].contains(&copy(abs(0xC104, U8), abs(0xC120, U8))),
        "{:?}",
        ops(&p, 0)
    );
    assert_eq!(ops(&p, 1)[0][0], copy(abs(0xC120, U8), imm(7, U8)));
}

#[test]
fn a_callee_that_runs_other_code_keeps_its_own_result() {
    // A barrier in inner (here a walk's exit) may run code that reads the
    // destination while inner runs.
    keeps(
        1,
        copy(abs(0xC120, U8), imm(3, U8)),
        chain(
            vec![block(
                vec![call(1, 0), copy(abs(0xC100, U8), abs(0xC120, U8))],
                Term::Return,
            )],
            vec![block(
                vec![copy(abs(0xC120, U8), imm(3, U8)), Op::LeaveFor],
                Term::Return,
            )],
        ),
    );
}

#[test]
fn a_local_read_before_it_is_written_keeps_its_place() {
    // inner returns into outer's $C100, which outer sets before the call;
    // on the path that skips the store inner returns its local's last value.
    keeps(
        1,
        copy(abs(0xC124, U8), imm(1, U8)),
        chain(
            vec![block(
                vec![copy(abs(0xC100, U8), imm(9, U8)), call(1, 0)],
                Term::Return,
            )],
            vec![
                block(vec![], if_var(1, 2)),
                block(vec![copy(abs(0xC124, U8), imm(1, U8))], goto(2)),
                block(vec![copy(abs(0xC100, U8), abs(0xC124, U8))], Term::Return),
            ],
        ),
    );
}

#[test]
fn a_routine_with_two_returns_keeps_its_local() {
    // The second `return` leaves the local set and the result as it was.
    keeps(
        0,
        copy(abs(0xC120, U8), abs(0xC124, U8)),
        program(
            vec![block(
                vec![call(0, 0), copy(abs(0xC010, U8), abs(0xC120, U8))],
                Term::Return,
            )],
            vec![routine(
                "inner",
                vec![
                    block(vec![copy(abs(0xC124, U8), imm(1, U8))], if_var(1, 2)),
                    block(vec![copy(abs(0xC120, U8), abs(0xC124, U8))], Term::Return),
                    block(vec![copy(abs(0xC124, U8), imm(2, U8))], Term::Return),
                ],
                0xC120,
                8,
            )],
        ),
    );
}

#[test]
fn a_callee_that_reads_the_result_keeps_the_local() {
    // inner calls peek (routine 1), which reads inner's `ret` by name
    // before inner sets it.
    keeps(
        0,
        copy(abs(0xC120, U8), abs(0xC124, U8)),
        program(
            vec![block(
                vec![call(0, 0), copy(abs(0xC010, U8), abs(0xC120, U8))],
                Term::Return,
            )],
            vec![
                routine(
                    "inner",
                    vec![
                        block(vec![copy(abs(0xC124, U8), imm(1, U8))], goto(1)),
                        block(
                            vec![call(1, 0), copy(abs(0xC120, U8), abs(0xC124, U8))],
                            Term::Return,
                        ),
                    ],
                    0xC120,
                    8,
                ),
                routine(
                    "peek",
                    vec![block(
                        vec![copy(abs(0xC011, U8), abs(0xC120, U8))],
                        Term::Return,
                    )],
                    0xC140,
                    4,
                ),
            ],
        ),
    );
}

#[test]
fn std_platformers_step_reads_no_copy_of_touchs_result() {
    let mut p = crate::support::lower("plat");
    ldh_opt::optimize(&mut p, &Passes::all());
    let by_name = |n: &str| {
        p.routines
            .iter()
            .find(|r| r.name == n)
            .unwrap_or_else(|| panic!("no routine {n}"))
    };
    let touch = by_name("platformer.touch").frame.expect("touch's frame");
    let in_touch = |o: &ldh_ir::lir::Operand| {
        matches!(o, ldh_ir::lir::Operand::Abs { address, .. }
            if *address >= touch.address && *address < touch.address + touch.bytes)
    };
    let step = by_name("platformer.step");
    let copied: Vec<&Op> = step
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Copy { src, .. } if in_touch(src)))
        .collect();
    assert!(
        copied.is_empty(),
        "step still copies touch's result: {copied:?}"
    );
    let ret_copies: Vec<&Op> = by_name("platformer.touch")
        .blocks
        .iter()
        .filter(|b| matches!(b.term, Term::Return))
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Copy { dst, src } if in_touch(src) && !in_touch(dst)))
        .collect();
    assert!(
        ret_copies.is_empty(),
        "touch still copies its hit: {ret_copies:?}"
    );
}
