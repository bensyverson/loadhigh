//! ldh-opt's specialization pass (06 ▸ Optimization passes, pass 2) on
//! hand-made LIR: a value every write of a private frame byte agrees on,
//! down a chain of calls, read as the constant; a record every caller
//! passes by pointer read as its bytes; and what stays a read: a byte two
//! callers pass differently, one an op computes, and a frame an `Addr`
//! exposes.

use ldh_ir::lir::{Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{Bool, I16, U8};

use crate::opt_support::*;

fn specialize(p: &mut Program) {
    optimize(p, &Passes::only(&[Pass::Specialize]));
}

fn props(dst: Operand, map: Operand, cx: Operand, cy: Operand) -> Op {
    Op::PropsAt { dst, map, cx, cy }
}

/// Routine 0 (frame `$C100`, 8 bytes): its map at `$C100`, passed on to
/// routine 1 (frame `$C110`), which reads the map there.
fn chain() -> Vec<ldh_ir::lir::Routine> {
    vec![
        routine(
            "outer",
            vec![block(
                vec![copy(abs(0xC110, U8), abs(0xC100, U8)), call(1, 0)],
                Term::Return,
            )],
            0xC100,
            8,
        ),
        routine(
            "inner",
            vec![block(
                vec![props(
                    abs(0xC118, U8),
                    abs(0xC110, U8),
                    abs(0xC112, I16),
                    abs(0xC114, I16),
                )],
                Term::Return,
            )],
            0xC110,
            9,
        ),
    ]
}

fn inner_ops(p: &Program) -> Vec<Op> {
    p.routines[1].blocks[0].ops.clone()
}

#[test]
fn a_map_every_call_passes_the_same_is_read_as_the_constant_down_the_chain() {
    let mut p = program(
        vec![block(
            vec![copy(abs(0xC100, U8), imm(0, U8)), call(0, 0)],
            Term::Return,
        )],
        chain(),
    );
    specialize(&mut p);
    assert_eq!(
        inner_ops(&p),
        vec![props(
            abs(0xC118, U8),
            imm(0, U8),
            abs(0xC112, I16),
            abs(0xC114, I16)
        )]
    );
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![copy(abs(0xC110, U8), imm(0, U8)), call(1, 0)]
    );
}

#[test]
fn a_record_every_caller_passes_by_pointer_is_read_as_its_bytes() {
    // The caller points `$C100` at a ROM record; routine 0 passes a
    // pointer to its third byte on to routine 1, whose reads through it
    // are the record's bytes, and whose `Addr` of it is the record from
    // there.
    let rec = vec![1, 2, 3, 4, 5];
    let ind = |ptr, offset, ty| Operand::Ind { ptr, offset, ty };
    let routines = vec![
        routine(
            "outer",
            vec![block(
                vec![
                    Op::Addr {
                        dst: 0xC110,
                        of: ind(0xC100, 2, U8),
                    },
                    call(1, 0),
                ],
                Term::Return,
            )],
            0xC100,
            8,
        ),
        routine(
            "inner",
            vec![block(
                vec![
                    copy(abs(0xC112, I16), ind(0xC110, 1, I16)),
                    Op::Addr {
                        dst: 0xC114,
                        of: ind(0xC110, 1, U8),
                    },
                ],
                Term::Return,
            )],
            0xC110,
            8,
        ),
    ];
    let mut p = program(
        vec![block(
            vec![
                Op::AddrData {
                    dst: 0xC100,
                    bytes: rec,
                },
                call(0, 0),
            ],
            Term::Return,
        )],
        routines,
    );
    specialize(&mut p);
    assert_eq!(
        inner_ops(&p),
        vec![
            copy(abs(0xC112, I16), imm(0x0504, I16)),
            Op::AddrData {
                dst: 0xC114,
                bytes: vec![4, 5],
            },
        ]
    );
}

#[test]
fn what_specialization_leaves_a_read() {
    // Script 0 passes 0 and 1 as the map; a second chain's map is also
    // written by a sum; a third's frame is exposed by an `Addr`.
    let mut routines = chain();
    let computed = routine(
        "computed",
        vec![block(
            vec![
                Op::Bin {
                    op: ldh_ir::lir::Arith::Add,
                    dst: abs(0xC120, U8),
                    a: abs(0xC000, U8),
                    b: imm(1, U8),
                },
                copy(abs(0xC121, U8), abs(0xC120, U8)),
            ],
            Term::Return,
        )],
        0xC120,
        2,
    );
    let exposed = routine(
        "exposed",
        vec![block(
            vec![copy(abs(0xC131, Bool), abs(0xC130, Bool))],
            Term::Return,
        )],
        0xC130,
        2,
    );
    // Beside them, a byte both writes agree on, so the pass ran.
    let agreed = routine(
        "agreed",
        vec![block(
            vec![copy(abs(0xC141, U8), abs(0xC140, U8))],
            Term::Return,
        )],
        0xC140,
        2,
    );
    routines.push(computed);
    routines.push(exposed);
    routines.push(agreed);
    let mut p = program(
        vec![block(
            vec![
                copy(abs(0xC100, U8), imm(0, U8)),
                call(0, 0),
                copy(abs(0xC100, U8), imm(1, U8)),
                call(0, 0),
                copy(abs(0xC120, U8), imm(3, U8)),
                call(2, 0),
                copy(abs(0xC130, Bool), imm(1, Bool)),
                Op::Addr {
                    dst: 0xC002,
                    of: abs(0xC130, Bool),
                },
                call(3, 0),
                copy(abs(0xC140, U8), imm(7, U8)),
                call(4, 0),
                copy(abs(0xC140, U8), imm(7, U8)),
                call(4, 0),
            ],
            Term::Return,
        )],
        routines,
    );
    let before = p.clone();
    specialize(&mut p);
    assert_eq!(p.routines[..4], before.routines[..4]);
    assert_eq!(
        p.routines[4].blocks[0].ops,
        vec![copy(abs(0xC141, U8), imm(7, U8))]
    );
}

#[test]
fn a_pointer_every_call_points_at_one_place_is_that_place() {
    // The caller passes its local at `$C104` by address every time: the
    // callee's read and write through the pointer are the local itself.
    let ind = |offset, ty| Operand::Ind {
        ptr: 0xC110,
        offset,
        ty,
    };
    let callee = routine(
        "inner",
        vec![block(
            vec![
                copy(abs(0xC112, U8), ind(1, U8)),
                copy(ind(0, U8), imm(1, U8)),
            ],
            Term::Return,
        )],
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
    specialize(&mut p);
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![
            copy(abs(0xC112, U8), abs(0xC105, U8)),
            copy(abs(0xC104, U8), imm(1, U8)),
        ]
    );
}
