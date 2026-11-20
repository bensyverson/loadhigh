//! Review rv180's ldh-opt probes. ldh-gb calls.rs ▸ spawn stores a
//! spawn's `at` and `ok` before it loads the arguments, so an argument
//! must not be rewritten to read either place.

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
#[ignore = "red probe: review rv180 F3, open"]
fn rv180_forward_does_not_read_a_spawns_argument_from_its_own_at() {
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
        !args.iter().any(|(_, a)| Some(a) == at.as_ref()),
        "an argument reads the spawn's own `at`, which the backend writes first: {ops:#?}"
    );
}

#[allow(dead_code)]
fn unused(_: Program) {}
