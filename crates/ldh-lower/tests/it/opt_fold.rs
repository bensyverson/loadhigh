//! ldh-opt's constant folding (06 ▸ Optimization passes, pass 5) on
//! hand-made LIR: a cast, a sum, a shift, a test and a branch on known
//! values replaced by their results, by the run-time rules; with
//! specialization, a field of the one record every caller passes; and
//! what stays because the interpreter would stop there: an overflow, a
//! division by zero, a cast that does not fit.

use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{Bool, Fx, I8, I16, U8};

use crate::opt_support::*;

fn fold(p: &mut Program) {
    optimize(p, &Passes::only(&[Pass::Fold]));
}

fn bin(op: Arith, dst: Operand, a: Operand, b: Operand) -> Op {
    Op::Bin { op, dst, a, b }
}

fn framed() -> Vec<ldh_ir::lir::Routine> {
    vec![routine("f", vec![block(vec![], Term::Return)], 0xC100, 4)]
}

#[test]
fn known_values_fold_by_the_run_time_rules() {
    let mut p = program(
        vec![
            block(
                vec![
                    copy(tmp(0, U8), imm(200, U8)),
                    Op::Cast {
                        dst: tmp(2, I16),
                        src: tmp(0, U8),
                    },
                    bin(Arith::Add, tmp(4, I16), tmp(2, I16), imm(-300, I16)),
                    Op::Shift {
                        dst: tmp(4, I16),
                        left: false,
                        n: 3,
                    },
                    bin(Arith::Mul, abs(0xC000, Fx), imm(384, Fx), imm(128, Fx)),
                    bin(Arith::SatAdd, abs(0xC002, U8), imm(250, U8), imm(9, U8)),
                    Op::Set {
                        dst: abs(0xC003, Bool),
                        cond: Cond::Compare {
                            op: Compare::Lt,
                            a: tmp(4, I16),
                            b: imm(0, I16),
                        },
                    },
                ],
                Term::If {
                    cond: Cond::Truthy(tmp(0, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![], Term::Return),
            block(vec![], Term::Return),
        ],
        framed(),
    );
    fold(&mut p);
    assert_eq!(
        p.scripts[0].blocks[0].ops,
        vec![
            copy(tmp(0, U8), imm(200, U8)),
            copy(tmp(2, I16), imm(200, I16)),
            copy(tmp(4, I16), imm(-100, I16)),
            // -100 >> 3 is -13 (floor), as ldh-tables shifts.
            copy(tmp(4, I16), imm(-13, I16)),
            // 1.5 * 0.5 = 0.75.
            copy(abs(0xC000, Fx), imm(192, Fx)),
            copy(abs(0xC002, U8), imm(255, U8)),
            copy(abs(0xC003, Bool), imm(1, Bool)),
        ]
    );
    assert_eq!(p.scripts[0].blocks[0].term, Term::Goto(1));
}

#[test]
fn what_would_stop_the_interpreter_stays() {
    // An `i8` sum past 127, a division by zero, a checked cast of 300 to
    // a `u8`; beside them a sum that fits folds, so the pass ran.
    let over = bin(Arith::Add, abs(0xC000, I8), imm(127, I8), imm(1, I8));
    let by_zero = bin(Arith::Div, abs(0xC001, U8), imm(4, U8), imm(0, U8));
    let narrow = Op::Cast {
        dst: abs(0xC002, U8),
        src: imm(300, I16),
    };
    let mut p = program(
        vec![block(
            vec![
                over.clone(),
                by_zero.clone(),
                narrow.clone(),
                bin(Arith::Add, abs(0xC003, I8), imm(100, I8), imm(27, I8)),
            ],
            Term::Return,
        )],
        framed(),
    );
    fold(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![over, by_zero, narrow, copy(abs(0xC003, I8), imm(127, I8))]
    );
}

#[test]
fn a_field_of_the_record_every_caller_passes_folds_with_specialization() {
    // The callee casts and adds a byte of the record its pointer always
    // points at: with specialization, both fold.
    let callee = routine(
        "f",
        vec![block(
            vec![
                Op::Cast {
                    dst: tmp(0, I16),
                    src: Operand::Ind {
                        ptr: 0xC100,
                        offset: 1,
                        ty: U8,
                    },
                },
                bin(Arith::Add, abs(0xC102, I16), tmp(0, I16), imm(1, I16)),
            ],
            Term::Return,
        )],
        0xC100,
        4,
    );
    let mut p = program(
        vec![block(
            vec![
                Op::AddrData {
                    dst: 0xC100,
                    bytes: vec![9, 12],
                },
                call(0, 0),
                copy(abs(0xC000, I16), abs(0xC102, I16)),
            ],
            Term::Return,
        )],
        vec![callee],
    );
    optimize(&mut p, &Passes::only(&[Pass::Specialize, Pass::Fold]));
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![
            copy(tmp(0, I16), imm(12, I16)),
            copy(abs(0xC102, I16), imm(13, I16)),
        ]
    );
}
