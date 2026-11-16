//! ldh-opt's `forward` pass on hand-made LIR: an argument carried from
//! its frame slot to its read, an address from `rarg` to the place, dead
//! stores into temporaries and private frames removed, a value computed
//! straight into its copy's destination, and a call's kept temporaries
//! cut to the live ones; and what it must leave: stores to state, a store
//! a call reads, a random draw, and a copy across a write through a
//! pointer.

use ldh_ir::lir::{Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{I16, Px, U8};

use crate::opt_support::*;

fn forward(p: &mut Program) {
    optimize(p, &Passes::only(&[Pass::Forward]));
}

/// A routine whose frame is `bytes` bytes at `address`, so the frame is
/// private; its body is not under test.
fn framed(address: u16, bytes: u16) -> ldh_ir::lir::Routine {
    routine("f", vec![block(vec![], Term::Return)], address, bytes)
}

fn shift(dst: Operand) -> Op {
    Op::Shift {
        dst,
        left: false,
        n: 1,
    }
}

fn ind(ptr: u16, offset: u16, ty: ldh_tables::Scalar) -> Operand {
    Operand::Ind { ptr, offset, ty }
}

#[test]
fn an_inlined_argument_reaches_its_read_and_the_copies_go() {
    // `n = half(n)` inlined: n to T0, T0 to the argument, the argument to
    // `ret`, `ret` shifted and copied back to n. What remains is n shifted.
    let mut p = program(
        vec![block(
            vec![
                copy(tmp(0, I16), abs(0xC000, I16)),
                copy(abs(0xC100, I16), tmp(0, I16)),
                copy(abs(0xC102, I16), abs(0xC100, I16)),
                shift(abs(0xC102, I16)),
                copy(abs(0xC000, I16), abs(0xC102, I16)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(script_ops(&p), vec![shift(abs(0xC000, I16))]);
}

#[test]
fn an_address_stored_for_rarg_is_forwarded_to_its_place() {
    // A record argument by address: the callee's reads through the pointer
    // become the owner's field, and the pointer's store goes.
    let base = Operand::Base { offset: 4, ty: Px };
    let mut p = program(
        vec![block(
            vec![
                Op::Addr {
                    dst: 0xC110,
                    of: base,
                },
                copy(abs(0xC112, U8), ind(0xC110, 2, U8)),
                copy(abs(0xC000, U8), abs(0xC112, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC110, 4)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![copy(abs(0xC000, U8), Operand::Base { offset: 6, ty: U8 })]
    );
}

#[test]
fn a_store_to_state_stays_and_a_write_through_a_pointer_stops_a_copy() {
    // The var's store stays; its value reaches the later read as the
    // constant. A pointer write may change the var, so T0's copy of it is
    // not replaced by the var after that write.
    let mut p = program(
        vec![block(
            vec![
                copy(abs(0xC000, U8), imm(1, U8)),
                copy(tmp(0, U8), abs(0xC000, U8)),
                copy(abs(0xC001, U8), tmp(0, U8)),
                copy(tmp(1, U8), abs(0xC002, U8)),
                copy(ind(0xC003, 0, U8), imm(2, U8)),
                copy(abs(0xC005, U8), tmp(1, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![
            copy(abs(0xC000, U8), imm(1, U8)),
            copy(abs(0xC001, U8), imm(1, U8)),
            copy(tmp(1, U8), abs(0xC002, U8)),
            copy(ind(0xC003, 0, U8), imm(2, U8)),
            copy(abs(0xC005, U8), tmp(1, U8)),
        ]
    );
}

#[test]
fn a_call_keeps_only_its_live_temporaries_and_its_arguments() {
    // T2 is dead past the call, T0 live: the call keeps one byte. The
    // store into the callee's frame stays (the call reads it), and so does
    // a random draw whose value no one reads.
    let mut p = program(
        vec![block(
            vec![
                copy(tmp(0, U8), abs(0xC000, U8)),
                copy(tmp(2, U8), abs(0xC001, U8)),
                copy(abs(0xC100, U8), tmp(2, U8)),
                call(0, 4),
                Op::Rand {
                    dst: tmp(3, U8),
                    lo: 0,
                    hi: 3,
                },
                copy(abs(0xC004, U8), tmp(0, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![
            copy(tmp(0, U8), abs(0xC000, U8)),
            copy(abs(0xC100, U8), abs(0xC001, U8)),
            call(0, 1),
            Op::Rand {
                dst: tmp(3, U8),
                lo: 0,
                hi: 3,
            },
            copy(abs(0xC004, U8), tmp(0, U8)),
        ]
    );
}

#[test]
fn a_value_live_into_another_block_is_kept() {
    // T0 is read by the next block's test: its copy stays.
    let mut p = program(
        vec![
            block(vec![copy(tmp(0, U8), abs(0xC000, U8))], goto(1)),
            block(
                vec![copy(abs(0xC100, U8), imm(0, U8))],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(tmp(0, U8)),
                    then: 2,
                    otherwise: 2,
                },
            ),
            block(vec![], Term::Return),
        ],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![copy(tmp(0, U8), abs(0xC000, U8))],
        "the dead frame store goes, the live temporary stays"
    );
}

#[test]
fn a_value_updated_in_place_moves_to_its_destination_from_its_first_def() {
    // Sokoban's grid.place (oracle sok-s4, first built with this pass): T0
    // is loaded, then updated in place, then copied on. The update reads
    // T0, so the value's def is the load, and both move to the `var` (the
    // update then reads the first `var`, which the copy made equal).
    let mut p = program(
        vec![block(
            vec![
                copy(tmp(0, U8), abs(0xC000, U8)),
                add(tmp(0, U8), tmp(0, U8), imm(1, U8)),
                copy(abs(0xC001, U8), tmp(0, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![
            copy(abs(0xC001, U8), abs(0xC000, U8)),
            add(abs(0xC001, U8), abs(0xC000, U8), imm(1, U8)),
        ]
    );
}
