//! Review rv180's ldh-opt probes. Forward reads an op's operands as they
//! stand before it, so an argument may become the spawn's own `at`; that
//! is right because ldh-gb calls.rs ▸ spawn loads the arguments before it
//! stores `at` and `ok` (an op's reads happen before its writes).

use ldh_ir::lir::{Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{U8, U16};

use crate::opt_support::*;

fn spawn_at(args: Vec<(u16, Operand)>, at: Operand) -> Op {
    Op::Spawn {
        kind: 0,
        group: 0,
        args,
        ok: None,
        at: Some(at),
        live_temps: None,
    }
}

/// `r = spawn K()` then `q = spawn K(link: r)`, as the lowering makes
/// them (spawn_values.rs: each spawn's `at` a fresh temporary, the first
/// copied into `r`).
#[test]
fn rv180_forward_may_read_a_spawns_argument_from_its_own_at() {
    let r = abs(0xC100, U16);
    let q = abs(0xC102, U16);
    let mut p = program(
        vec![block(
            vec![
                spawn_at(vec![(2, imm(5, U8))], tmp(0, U16)),
                copy(r.clone(), tmp(0, U16)),
                spawn_at(vec![(2, imm(9, U8)), (3, r.clone())], tmp(0, U16)),
                copy(q.clone(), tmp(0, U16)),
            ],
            Term::Return,
        )],
        vec![],
    );
    optimize(&mut p, &Passes::only(&[Pass::Forward]));
    let ops = script_ops(&p);
    let second = ops
        .iter()
        .filter(|op| matches!(op, Op::Spawn { .. }))
        .nth(1)
        .expect("two spawns");
    let Op::Spawn { args, at, .. } = second else {
        unreachable!()
    };
    assert!(
        args.iter().any(|(_, a)| Some(a) == at.as_ref()),
        "forward no longer reads the argument from the temporary: {ops:#?}"
    );
}

#[allow(dead_code)]
fn unused(_: Program) {}
