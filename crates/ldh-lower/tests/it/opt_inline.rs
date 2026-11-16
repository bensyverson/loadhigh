//! ldh-opt's inlining pass (06 ▸ Optimization passes, pass 1) on
//! hand-made LIR: what it expands, where its blocks go, how the callee's
//! temporaries move, and what it leaves as a call.

use ldh_ir::lir::{Op, Term};
use ldh_opt::{INLINE_OPS, Pass, Passes, optimize};
use ldh_tables::Scalar::{I16, U8};

use crate::opt_support::*;

fn inline(p: &mut ldh_ir::lir::Program) {
    optimize(p, &Passes::only(&[Pass::Inline]));
}

/// `half`: ret (`$C102`) = p (`$C100`) >> 1, one block.
fn half() -> ldh_ir::lir::Routine {
    routine(
        "half",
        vec![block(
            vec![
                copy(abs(0xC102, I16), abs(0xC100, I16)),
                Op::Shift {
                    dst: abs(0xC102, I16),
                    left: false,
                    n: 1,
                },
            ],
            Term::Return,
        )],
        0xC100,
        4,
    )
}

#[test]
fn a_one_block_routine_is_expanded_in_place_of_its_call() {
    let mut p = program(
        vec![block(
            vec![
                copy(abs(0xC100, I16), abs(0xC000, I16)),
                call(0, 0),
                copy(abs(0xC000, I16), abs(0xC102, I16)),
            ],
            Term::Return,
        )],
        vec![half()],
    );
    inline(&mut p);
    assert_eq!(
        p.scripts[0].blocks,
        vec![block(
            vec![
                copy(abs(0xC100, I16), abs(0xC000, I16)),
                copy(abs(0xC102, I16), abs(0xC100, I16)),
                Op::Shift {
                    dst: abs(0xC102, I16),
                    left: false,
                    n: 1,
                },
                copy(abs(0xC000, I16), abs(0xC102, I16)),
            ],
            Term::Return,
        )]
    );
    assert!(p.routines.is_empty(), "the uncalled routine is dropped");
}

#[test]
fn a_callees_temporaries_move_past_those_the_call_keeps() {
    // The caller keeps T0..T1 across the call; the callee's T0 becomes T2,
    // and a call inside it keeps the caller's two bytes too.
    let big = routine(
        "big",
        vec![block(vec![copy(tmp(0, U8), abs(0xC000, U8))], Term::Return)],
        0xC110,
        2,
    );
    let leaf = routine("leaf", vec![block(vec![], Term::Return)], 0xC120, 2);
    let mid = routine(
        "mid",
        vec![block(
            vec![
                copy(tmp(0, U8), imm(1, U8)),
                call(2, 1),
                copy(abs(0xC111, U8), tmp(0, U8)),
            ],
            Term::Return,
        )],
        0xC110,
        2,
    );
    let mut p = program(
        vec![block(
            vec![copy(tmp(0, I16), abs(0xC000, I16)), call(0, 2), call(1, 2)],
            Term::Return,
        )],
        vec![mid, big, leaf],
    );
    // `leaf` stays a call (made unexpandable by its size).
    p.routines[2].blocks[0].ops = vec![copy(abs(0xC120, U8), imm(0, U8)); INLINE_OPS + 1];
    inline(&mut p);
    let ops = script_ops(&p);
    assert_eq!(
        ops,
        vec![
            copy(tmp(0, I16), abs(0xC000, I16)),
            copy(tmp(2, U8), imm(1, U8)),
            call(0, 3),
            copy(abs(0xC111, U8), tmp(2, U8)),
            copy(tmp(2, U8), abs(0xC000, U8)),
        ]
    );
    assert_eq!(p.routines.len(), 1, "only `leaf` is still called");
    assert_eq!(p.routines[0].name, "leaf");
}

#[test]
fn a_longer_routine_is_appended_and_the_calling_block_split() {
    // abs1: if x < 0 then x = 0 - x; two blocks past its entry.
    let abs1 = routine(
        "abs1",
        vec![
            block(
                vec![],
                Term::If {
                    cond: ldh_ir::lir::Cond::Compare {
                        op: ldh_ir::lir::Compare::Lt,
                        a: abs(0xC100, I16),
                        b: imm(0, I16),
                    },
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![copy(abs(0xC100, I16), imm(0, I16))], goto(2)),
            block(vec![], Term::Return),
        ],
        0xC100,
        2,
    );
    let mut p = program(
        vec![
            block(
                vec![
                    copy(abs(0xC000, I16), imm(5, I16)),
                    call(0, 0),
                    copy(abs(0xC002, I16), imm(1, I16)),
                ],
                Term::Yield { resume: 1 },
            ),
            block(vec![], goto(0)),
        ],
        vec![abs1],
    );
    inline(&mut p);
    let b = &p.scripts[0].blocks;
    assert_eq!(
        b.len(),
        2 + 3 + 1,
        "the callee's three blocks and the rest appended"
    );
    assert_eq!(b[0].ops, vec![copy(abs(0xC000, I16), imm(5, I16))]);
    assert_eq!(b[0].term, goto(2), "block 0 jumps to the callee's entry");
    assert_eq!(b[1].term, goto(0), "block 1 keeps its index and its term");
    assert!(matches!(
        b[2].term,
        Term::If {
            then: 3,
            otherwise: 4,
            ..
        }
    ));
    assert_eq!(b[3].term, goto(4));
    assert_eq!(b[4].term, goto(5), "the callee's return goes to the rest");
    assert_eq!(b[5].ops, vec![copy(abs(0xC002, I16), imm(1, I16))]);
    assert_eq!(
        b[5].term,
        Term::Yield { resume: 1 },
        "the rest ends as block 0 did"
    );
}

#[test]
fn a_routine_calling_a_small_one_is_measured_with_it_inlined() {
    // `twice` calls `half` twice: 2 + 2 ops and two stores after inlining,
    // under the limit, so it is inlined too, and both routines go.
    let twice = routine(
        "twice",
        vec![block(
            vec![
                copy(abs(0xC100, I16), abs(0xC110, I16)),
                call(1, 0),
                copy(abs(0xC100, I16), abs(0xC102, I16)),
                call(1, 0),
                copy(abs(0xC112, I16), abs(0xC102, I16)),
            ],
            Term::Return,
        )],
        0xC110,
        4,
    );
    let mut p = program(
        vec![block(vec![call(0, 0)], Term::Return)],
        vec![twice, half()],
    );
    inline(&mut p);
    assert!(p.routines.is_empty());
    assert_eq!(script_ops(&p).len(), 7);
    assert!(
        !script_ops(&p)
            .iter()
            .any(|op| matches!(op, Op::Call { .. }))
    );
}

#[test]
fn what_inlining_leaves_as_a_call() {
    // Too long; would need more than 8 bytes of temporaries; leaves a
    // `for` over a pool.
    let long = routine(
        "long",
        vec![block(
            vec![copy(abs(0xC100, U8), imm(0, U8)); INLINE_OPS + 1],
            Term::Return,
        )],
        0xC100,
        1,
    );
    let wide = routine(
        "wide",
        vec![block(vec![copy(tmp(4, I16), imm(0, I16))], Term::Return)],
        0xC110,
        1,
    );
    let leaves = routine(
        "leaves",
        vec![block(vec![Op::LeaveFor], Term::Return)],
        0xC120,
        1,
    );
    let mut p = program(
        vec![block(
            vec![
                call(0, 0),
                copy(tmp(0, I16), imm(0, I16)),
                copy(tmp(2, I16), imm(0, I16)),
                call(1, 4),
                call(2, 0),
                call(3, 0),
            ],
            Term::Return,
        )],
        // `half` beside them is inlined, so the pass ran.
        vec![long, wide, leaves, half()],
    );
    inline(&mut p);
    let calls: Vec<Op> = script_ops(&p)
        .into_iter()
        .filter(|op| matches!(op, Op::Call { .. }))
        .collect();
    assert_eq!(calls, vec![call(0, 0), call(1, 4), call(2, 0)]);
    assert_eq!(p.routines.len(), 3);
}

#[test]
fn forwarding_first_lets_a_call_keeping_dead_temporaries_be_inlined() {
    // The call keeps T0 to T3, which nothing reads after it, and `wide`
    // needs T4 and T5: 4 + 6 bytes do not fit LIR's 8 until forwarding,
    // run before inlining too, cuts the kept ones to none.
    let wide = routine(
        "wide",
        vec![block(
            vec![
                copy(tmp(4, I16), abs(0xC000, I16)),
                Op::Shift {
                    dst: tmp(4, I16),
                    left: false,
                    n: 1,
                },
                copy(abs(0xC002, I16), tmp(4, I16)),
                copy(abs(0xC004, I16), tmp(4, I16)),
            ],
            Term::Return,
        )],
        0xC110,
        1,
    );
    let mut p = program(
        vec![block(
            vec![
                copy(tmp(0, I16), abs(0xC006, I16)),
                copy(abs(0xC008, I16), tmp(0, I16)),
                call(0, 4),
            ],
            Term::Return,
        )],
        vec![wide],
    );
    optimize(&mut p, &Passes::all());
    assert!(
        !script_ops(&p)
            .iter()
            .any(|op| matches!(op, Op::Call { .. })),
        "{:?}",
        script_ops(&p)
    );
    assert!(p.routines.is_empty());
}
