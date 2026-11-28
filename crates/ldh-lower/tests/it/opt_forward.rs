//! ldh-opt's `forward` pass on hand-made LIR: an argument carried from
//! its frame slot to its read, an address from `rarg` to the place, dead
//! stores into temporaries and private frames removed, a value computed
//! straight into its copy's destination, and a call's kept temporaries
//! cut to the live ones; and what it must leave: stores to state, a store
//! a call reads, a random draw, and a copy across a write through a
//! pointer.

use ldh_ir::lir::{Op, Operand, Program, Term, TextPiece};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{Bool, I16, Px, U8, U16};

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
                    stream: None,
                },
                copy(abs(0xC004, U8), tmp(0, U8)),
            ],
            Term::Return,
        )],
        // The callee reads its argument (a callee that reads none would let
        // the store go: a call reads only what its callee reads first).
        vec![routine(
            "f",
            vec![block(
                vec![copy(abs(0xC008, U8), abs(0xC100, U8))],
                Term::Return,
            )],
            0xC100,
            4,
        )],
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
                stream: None,
            },
            copy(abs(0xC004, U8), tmp(0, U8)),
        ]
    );
}

#[test]
fn a_routine_leaves_at_its_return_only_what_a_caller_reads_after() {
    // The routine stores a local no read needs and its `ret`, which the
    // caller reads after the call: the local's store goes, `ret`'s stays.
    let body = block(
        vec![
            copy(abs(0xC101, U8), imm(1, U8)),
            copy(abs(0xC102, U8), imm(2, U8)),
        ],
        Term::Return,
    );
    let mut p = program(
        vec![block(
            vec![call(0, 0), copy(abs(0xC000, U8), abs(0xC102, U8))],
            Term::Return,
        )],
        vec![routine("f", vec![body], 0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![copy(abs(0xC102, U8), imm(2, U8))]
    );
}

#[test]
fn a_call_in_a_loop_reads_only_what_its_callee_reads_first() {
    // The call reads its argument, not the local its callee stores and
    // never reads, so the next turn of the loop does not keep that store.
    let body = block(
        vec![
            copy(abs(0xC101, U8), imm(1, U8)),
            copy(abs(0xC000, U8), abs(0xC100, U8)),
        ],
        Term::Return,
    );
    let mut p = program(
        vec![
            block(vec![], goto(1)),
            block(
                vec![copy(abs(0xC100, U8), abs(0xC002, U8)), call(0, 0)],
                Term::If {
                    cond: ldh_ir::lir::Cond::Truthy(abs(0xC003, U8)),
                    then: 1,
                    otherwise: 2,
                },
            ),
            block(vec![], Term::Return),
        ],
        vec![routine("f", vec![body], 0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        p.routines[0].blocks[0].ops,
        vec![copy(abs(0xC000, U8), abs(0xC100, U8))]
    );
}

#[test]
fn a_bool_only_tested_for_truth_is_the_byte_it_tests() {
    // T1 is set from the mask's truth and only tested (by a branch and by
    // a var's set): the set goes. T2's is copied to a var, so it stays,
    // moved into the var's set.
    let mask = |dst| Op::Bin {
        op: ldh_ir::lir::Arith::And,
        dst,
        a: abs(0xC000, U8),
        b: imm(4, U8),
    };
    let set = |dst, s| Op::Set {
        dst,
        cond: ldh_ir::lir::Cond::Truthy(s),
    };
    let tested = ldh_ir::lir::Cond::Truthy(tmp(1, Bool));
    let mut p = program(
        vec![
            block(
                vec![
                    mask(tmp(1, U8)),
                    set(tmp(1, Bool), tmp(1, U8)),
                    mask(tmp(2, U8)),
                    set(tmp(2, Bool), tmp(2, U8)),
                    copy(abs(0xC001, Bool), tmp(2, Bool)),
                    set(abs(0xC002, Bool), tmp(1, Bool)),
                ],
                Term::If {
                    cond: tested.clone(),
                    then: 1,
                    otherwise: 1,
                },
            ),
            block(vec![], Term::Return),
        ],
        vec![framed(0xC100, 4)],
    );
    forward(&mut p);
    assert_eq!(
        p.scripts[0].blocks[0].ops,
        vec![
            mask(tmp(1, U8)),
            mask(tmp(2, U8)),
            set(abs(0xC001, Bool), tmp(2, U8)),
            set(abs(0xC002, Bool), tmp(1, Bool)),
        ]
    );
}

#[test]
fn a_frame_is_private_below_the_first_byte_an_addr_exposes() {
    // `Addr` exposes the frame from `$C104` up: a store below it no read
    // needs goes, a store above it stays (a pointer may read it).
    let mut p = program(
        vec![block(
            vec![
                copy(abs(0xC101, U8), imm(1, U8)),
                Op::Addr {
                    dst: 0xC002,
                    of: abs(0xC104, U8),
                },
                copy(abs(0xC105, U8), imm(2, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 8)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![
            Op::Addr {
                dst: 0xC002,
                of: abs(0xC104, U8),
            },
            copy(abs(0xC105, U8), imm(2, U8)),
        ]
    );
}

/// A computed index's cursor is set from the array's address as a
/// constant (`Bin` of an `Imm`, indexed.rs ▸ `point`), not with `Addr`,
/// so the address escapes too: a store above it stays, and a frame array's
/// starts are not read as dead (leaf Zu3wlV: a local array of records at a
/// computed index read WRAM that power-on had left).
#[test]
fn an_address_as_a_cursors_start_exposes_the_frame() {
    let cursor = 0xC004;
    let start = Op::Bin {
        op: ldh_ir::lir::Arith::Add,
        dst: abs(cursor, U16),
        a: imm(0xC102, U16),
        b: imm(0, U16),
    };
    let mut p = program(
        vec![block(
            vec![
                copy(abs(0xC101, U8), imm(1, U8)),
                start.clone(),
                copy(abs(0xC103, U8), imm(2, U8)),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 8)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![start, copy(abs(0xC103, U8), imm(2, U8))],
        "a store below the exposed byte goes, one above it stays"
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
fn a_text_drawn_from_a_stored_place_keeps_its_store() {
    // A proc's local text (`let n = "MAJOR"; text n at …`): the store
    // writes the place's descriptor, and the draw reads the place. The
    // read is not an operand, so liveness must mark the text place, or
    // the store looks dead and the ROM draws nothing (DeepSeek DX,
    // PkkxZK; the interpreter runs the AST and is unaffected).
    let store = copy(abs(0xC100, U16), imm(1, U16));
    let draw = Op::Text {
        address: 0x9800,
        pieces: vec![TextPiece::Stored { address: 0xC100 }],
        allow_tear: false,
        run: None,
    };
    let mut p = program(
        vec![block(vec![store.clone(), draw.clone()], Term::Return)],
        vec![framed(0xC100, 2)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![store, draw],
        "the draw reads the text place, so its store stays"
    );
}

#[test]
fn a_text_hole_copy_keeps_the_text_it_copies() {
    // `let a = "MAJOR"; let m = "<{a}>"; text m at …`: a's store, the
    // hole's `TextCopy` of a's place into the staging, then the draw of
    // the text that holds the staging. The copy reads a's place, so
    // liveness must mark it, or a's store looks dead and the ROM draws an
    // unwritten value (the closure review of DeepSeek DX's PkkxZK).
    let store = copy(abs(0xC100, U16), imm(1, U16));
    let copy_hole = Op::TextCopy {
        dst: 0xC200,
        src: 0xC100,
    };
    let stage = copy(abs(0xC200, U16), imm(2, U16));
    let draw = Op::Text {
        address: 0x9800,
        pieces: vec![TextPiece::Stored { address: 0xC200 }],
        allow_tear: false,
        run: None,
    };
    let mut p = program(
        vec![block(
            vec![
                store.clone(),
                copy_hole.clone(),
                stage.clone(),
                draw.clone(),
            ],
            Term::Return,
        )],
        vec![framed(0xC100, 2), framed(0xC200, 2)],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![store, copy_hole, stage, draw],
        "the TextCopy reads the place it copies, so its store stays"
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
