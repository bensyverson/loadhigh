//! ldh-opt's fold pass reassociating a chain of constant adds and
//! subtracts (06 Revision 610; rulings ▸ Hundred-sixth round 2): two
//! adjacent ops `t = x ± k1` then `d = t ± k2`, every operand of one
//! type, become one, `d = x ± (k1 ± k2)` wrapped to the type, when the
//! wrapped result is provably identical, even where the first sum would
//! overflow (the ROM wraps, and a checked overflow stops the interpreter
//! before anything reads it). What stays as written: operands of two
//! widths, a saturating op, a checked cast between, and a first op whose
//! source the second's destination would overwrite.

use ldh_ir::lir::{Arith, Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{self, I8, I16, Px, U8};

use crate::opt_support::*;

fn fold(p: &mut Program) {
    optimize(p, &Passes::only(&[Pass::Fold]));
}

fn bin(op: Arith, dst: Operand, a: Operand, b: Operand) -> Op {
    Op::Bin { op, dst, a, b }
}

fn folded(ops: Vec<Op>) -> Vec<Op> {
    let mut p = program(vec![block(ops, Term::Return)], vec![]);
    fold(&mut p);
    script_ops(&p)
}

/// `box_right`'s chain as move_x lowers it: a temporary taking `+ 1` and
/// `+ 15` in place, then `− 1` into a frame byte, is one sum into the
/// frame byte; the temporary's own sum stays after it for any later read
/// (the forward pass removes it when none reads it).
#[test]
fn a_chain_of_constant_adds_is_one_sum() {
    let t = tmp(0, I16);
    let d = abs(0xC41D, I16);
    let got = folded(vec![
        bin(Arith::Add, t.clone(), t.clone(), imm(1, I16)),
        bin(Arith::Add, t.clone(), t.clone(), imm(15, I16)),
        bin(Arith::Sub, d.clone(), t.clone(), imm(1, I16)),
    ]);
    assert_eq!(
        got,
        vec![
            bin(Arith::Add, d, t.clone(), imm(15, I16)),
            bin(Arith::Add, t.clone(), t, imm(16, I16)),
        ]
    );
}

/// A temporary set from another place, then summed on: the second op
/// reads the first's source.
#[test]
fn a_sum_of_a_sum_reads_the_first_source() {
    let x = abs(0xC562, Px);
    let t = tmp(2, Px);
    let got = folded(vec![
        bin(Arith::Add, t.clone(), x.clone(), imm(255, Px)),
        bin(Arith::Sub, abs(0xC100, Px), t.clone(), imm(256, Px)),
    ]);
    assert_eq!(
        got,
        vec![
            bin(Arith::Add, t, x.clone(), imm(255, Px)),
            bin(Arith::Add, abs(0xC100, Px), x, imm(-1, Px)),
        ]
    );
}

/// Where the first sum overflows its type, the combined constant is the
/// wrapped sum, and for every value of the type the one op gives what
/// the two give, wrapped.
#[test]
fn an_overflowing_intermediate_folds_to_the_identical_wrapped_result() {
    let cases: [(Scalar, Arith, i64, Arith, i64, i64); 4] = [
        (U8, Arith::Add, 200, Arith::Add, 100, 44),
        (I8, Arith::Add, 100, Arith::Add, 100, -56),
        (I8, Arith::Sub, 100, Arith::Add, -100, 56),
        (I16, Arith::Add, 30000, Arith::Add, 30000, -5536),
    ];
    for (ty, op1, k1, op2, k2, want) in cases {
        let t = tmp(0, ty);
        let got = folded(vec![
            bin(op1, t.clone(), t.clone(), imm(k1, ty)),
            bin(op2, t.clone(), t.clone(), imm(k2, ty)),
        ]);
        assert_eq!(
            got,
            vec![bin(Arith::Add, t.clone(), t.clone(), imm(want, ty))],
            "{ty:?}"
        );
        let sign = |op: Arith, k: i64| if op == Arith::Add { k } else { -k };
        let span: Vec<i64> = if ty.bits() <= 8 {
            (0..256).map(|r| ty.wrap(r)).collect()
        } else {
            (-32768..32768).step_by(97).collect()
        };
        for x in span {
            let two = ty.wrap(i128::from(
                ty.wrap(i128::from(x + sign(op1, k1))) + sign(op2, k2),
            ));
            assert_eq!(two, ty.wrap(i128::from(x + want)), "{ty:?} at {x}");
        }
    }
}

/// What must stay as written: operands of two widths, a saturating op in
/// the chain, a checked cast between the sums, and a first op that
/// writes its own source when the second's destination is that source
/// too (no order of the two keeps both values).
#[test]
fn chains_whose_reassociation_could_change_the_result_stay() {
    let mixed = vec![
        bin(Arith::Add, tmp(0, U8), tmp(0, U8), imm(200, U8)),
        Op::Cast {
            dst: tmp(2, I16),
            src: tmp(0, U8),
        },
        bin(Arith::Add, tmp(2, I16), tmp(2, I16), imm(100, I16)),
    ];
    assert_eq!(folded(mixed.clone()), mixed);
    let widths = vec![
        bin(Arith::Add, tmp(0, I16), tmp(0, I16), imm(1, I16)),
        bin(Arith::Add, tmp(0, I8), tmp(0, I8), imm(1, I8)),
    ];
    assert_eq!(folded(widths.clone()), widths);
    let saturating = vec![
        bin(Arith::SatAdd, tmp(0, U8), tmp(0, U8), imm(200, U8)),
        bin(Arith::Sub, tmp(0, U8), tmp(0, U8), imm(100, U8)),
    ];
    assert_eq!(folded(saturating.clone()), saturating);
    let saturating_last = vec![
        bin(Arith::Add, tmp(0, U8), tmp(0, U8), imm(200, U8)),
        bin(Arith::SatSub, tmp(0, U8), tmp(0, U8), imm(100, U8)),
    ];
    assert_eq!(folded(saturating_last.clone()), saturating_last);
    let narrowed = vec![
        bin(Arith::Add, tmp(0, I16), tmp(0, I16), imm(300, I16)),
        Op::Cast {
            dst: tmp(2, U8),
            src: tmp(0, I16),
        },
        bin(Arith::Add, tmp(2, U8), tmp(2, U8), imm(1, U8)),
    ];
    assert_eq!(folded(narrowed.clone()), narrowed);
    // t = t + 1 then t' (overlapping t) = t + 2: the second's destination
    // clobbers the first's in a way no single op reproduces.
    let clobber = vec![
        bin(Arith::Add, tmp(0, I16), tmp(0, I16), imm(1, I16)),
        bin(Arith::Add, tmp(1, I16), tmp(0, I16), imm(2, I16)),
    ];
    assert_eq!(folded(clobber.clone()), clobber);
}
