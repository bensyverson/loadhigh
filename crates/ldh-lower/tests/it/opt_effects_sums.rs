//! Leaf 4p9wjj: the effect check adds up a run's sums on one place only
//! where it knows every one of them. A sum of an amount it does not know
//! followed by a constant one is a run of an unknown total, which `forward`
//! and `fold`, knowing the amount, may make one constant sum.

use ldh_ir::lir::{Op, Operand, Program, Term};
use ldh_opt::{Passes, check_pass, check_step, optimize, optimize_checked};
use ldh_tables::Scalar::U8;

use crate::opt_support::*;
use crate::support::lower_text;

/// The state byte summed into.
const X: u16 = 0xC000;
/// A state byte whose value the check does not know.
const V: u16 = 0xC010;

fn sum(amount: Operand) -> Op {
    add(abs(X, U8), abs(X, U8), amount)
}

fn emit() -> Op {
    Op::Emit {
        event: 1,
        via: ldh_ir::lir::EmitVia::Vector,
        live_temps: 0,
        tear: false,
    }
}

fn one(ops: Vec<Op>) -> Program {
    program(vec![block(ops, Term::Return)], vec![])
}

/// bank_callers.rs's source: every amount summed into `x` is a constant by
/// the way it arrives, through a parameter's frame byte.
fn callers() -> Program {
    lower_text(
        "callers",
        "game Callers { target: dmg, edition: 1 }\nvar x: u8 = 0\n\
         proc leaf(n: u8) { x +%= n }\n\
         proc hot(n: u8) {\n  leaf(n)\n  x +%= n\n}\n\
         proc filler(n: u8) { x +%= n }\n\
         scene One {\n  loop {\n    hot(1)\n    hot(2)\n    filler(3)\n    yield\n  }\n}\n\
         start One\n",
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn sums_of_parameters_folded_to_one_constant_sum_are_accepted() {
    let mut p = callers();
    optimize_checked(&mut p, &Passes::all()).unwrap_or_else(|v| panic!("{v}"));
}

#[test]
fn an_unknown_sum_then_a_constant_one_may_become_another_constant() {
    let before = one(vec![sum(abs(V, U8)), sum(imm(3, U8)), emit()]);
    let after = one(vec![sum(imm(4, U8)), emit()]);
    check_step(&before, &after).unwrap_or_else(|v| panic!("{v}"));
}

/// The unknown total stays unknown through every later constant sum.
#[test]
fn constant_sums_after_an_unknown_one_do_not_make_the_total_known() {
    let before = one(vec![sum(abs(V, U8)), sum(imm(3, U8)), sum(imm(2, U8))]);
    let after = one(vec![sum(imm(9, U8))]);
    check_step(&before, &after).unwrap_or_else(|v| panic!("{v}"));
}

// What is still caught.

#[test]
fn a_wrong_total_of_constant_sums_is_refused() {
    let before = one(vec![sum(imm(1, U8)), sum(imm(2, U8))]);
    check_step(&before, &one(vec![sum(imm(3, U8))])).unwrap_or_else(|v| panic!("{v}"));
    assert!(check_step(&before, &one(vec![sum(imm(4, U8))])).is_err());
}

#[test]
fn a_wrong_total_of_a_constant_then_a_sum_is_not_a_sum() {
    let before = one(vec![copy(abs(X, U8), imm(5, U8)), sum(imm(1, U8))]);
    check_step(&before, &one(vec![copy(abs(X, U8), imm(6, U8))])).unwrap_or_else(|v| panic!("{v}"));
    assert!(check_step(&before, &one(vec![])).is_err());
}

#[test]
fn an_unknown_sum_folded_across_an_emit_is_refused() {
    let before = one(vec![sum(abs(V, U8)), emit(), sum(imm(3, U8))]);
    let after = one(vec![emit(), sum(imm(4, U8))]);
    assert!(check_step(&before, &after).is_err());
}

/// A defect planted after the real passes on the source the check alarmed
/// on: the one store they leave dropped, or made to another byte.
#[test]
fn a_planted_defect_in_the_optimized_callers_is_refused() {
    let ran = |plant: fn(&mut Vec<Op>)| {
        check_pass(&mut callers(), |p| {
            optimize(p, &Passes::all());
            let ops = (p.scripts[0].blocks.iter_mut())
                .map(|b| &mut b.ops)
                .find(|ops| !ops.is_empty())
                .expect("the loop's sum");
            assert_eq!(ops.len(), 1, "{ops:?}");
            plant(ops);
        })
    };
    ran(|_| {}).unwrap_or_else(|v| panic!("{v}"));
    assert!(ran(Vec::clear).is_err(), "the store dropped");
    assert!(
        ran(|ops| {
            let Op::Bin {
                dst: Operand::Abs { address, .. },
                ..
            } = &mut ops[0]
            else {
                panic!("{ops:?}")
            };
            *address += 1;
        })
        .is_err(),
        "the store moved"
    );
}
