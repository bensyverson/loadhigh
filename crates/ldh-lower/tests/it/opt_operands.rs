//! ldh-opt sees every operand an op reads (leaf 3K5e5Q): a `blit`'s
//! column and row, and a spawn's arguments, which the backend reads after
//! the kind's defaults routine ran (ldh-gb calls.rs ▸ spawn), so only a
//! value that survives that routine may stand in for one.

use ldh_ir::lir::{BlitPicture, Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::U8;

use crate::opt_support::*;

fn run(p: &mut Program, pass: Pass) {
    optimize(p, &Passes::only(&[pass]));
}

fn blit(col: Operand, row: Operand) -> Op {
    Op::Blit {
        picture: BlitPicture::Fixed(0),
        col,
        row,
        allow_tear: false,
    }
}

/// A spawn of kind 0 into group 0 storing `args`, its defaults run by
/// code and `live_temps` bytes of temporaries kept across it (`None`: no
/// code).
fn spawn(args: Vec<(u16, Operand)>, live_temps: Option<u8>) -> Op {
    Op::Spawn {
        kind: 0,
        group: 0,
        args,
        ok: None,
        at: None,
        live_temps,
    }
}

fn one_block(ops: Vec<Op>) -> Program {
    program(vec![block(ops, Term::Return)], vec![])
}

#[test]
fn a_temporary_feeding_a_blit_is_not_dead() {
    let mut p = one_block(vec![
        copy(tmp(0, U8), abs(0xC000, U8)),
        copy(tmp(1, U8), abs(0xC001, U8)),
        blit(tmp(0, U8), tmp(1, U8)),
    ]);
    run(&mut p, Pass::Forward);
    // The column and row are read from the temporaries, which stay set
    // (a temporary is no dearer than an absolute place).
    assert_eq!(
        script_ops(&p),
        vec![
            copy(tmp(0, U8), abs(0xC000, U8)),
            copy(tmp(1, U8), abs(0xC001, U8)),
            blit(tmp(0, U8), tmp(1, U8)),
        ]
    );
}

#[test]
fn a_constant_reaches_a_blits_column_and_row() {
    let mut p = one_block(vec![
        copy(tmp(0, U8), imm(3, U8)),
        copy(tmp(1, U8), imm(4, U8)),
        blit(tmp(0, U8), tmp(1, U8)),
    ]);
    run(&mut p, Pass::Forward);
    assert_eq!(script_ops(&p), vec![blit(imm(3, U8), imm(4, U8))]);
}

#[test]
fn a_blit_leaves_a_copy_it_does_not_read_across_its_write() {
    // A blit queues a write: a state change, so no field's copy survives
    // it, but a temporary's does.
    let mut p = one_block(vec![
        copy(tmp(0, U8), abs(0xC000, U8)),
        blit(imm(0, U8), imm(0, U8)),
        copy(abs(0xC010, U8), tmp(0, U8)),
    ]);
    run(&mut p, Pass::Forward);
    assert_eq!(
        script_ops(&p),
        vec![
            copy(tmp(0, U8), abs(0xC000, U8)),
            blit(imm(0, U8), imm(0, U8)),
            copy(abs(0xC010, U8), tmp(0, U8)),
        ]
    );
}

#[test]
fn a_spawn_argument_is_not_carried_to_a_temporary_the_defaults_clobber() {
    // `T0` is kept across the defaults routine (live_temps 1), `T4` is not.
    let mut p = one_block(vec![
        copy(tmp(4, U8), abs(0xC000, U8)),
        copy(tmp(0, U8), tmp(4, U8)),
        spawn(vec![(2, tmp(0, U8))], Some(1)),
    ]);
    run(&mut p, Pass::Forward);
    let args = spawn_args(&p);
    assert_eq!(args, vec![(2, tmp(0, U8))]);
}

#[test]
fn a_spawn_argument_is_not_carried_to_a_var_the_defaults_may_change() {
    let mut p = one_block(vec![
        copy(abs(0xC010, U8), abs(0xC000, U8)),
        spawn(vec![(2, abs(0xC010, U8))], Some(0)),
    ]);
    run(&mut p, Pass::Forward);
    assert_eq!(spawn_args(&p), vec![(2, abs(0xC010, U8))]);
}

#[test]
fn a_spawn_argument_is_not_folded_to_a_value_the_defaults_may_change() {
    let mut p = one_block(vec![
        copy(abs(0xC000, U8), imm(3, U8)),
        spawn(vec![(2, abs(0xC000, U8))], Some(0)),
    ]);
    run(&mut p, Pass::Fold);
    assert_eq!(spawn_args(&p), vec![(2, abs(0xC000, U8))]);
}

#[test]
fn a_spawn_with_no_code_still_takes_its_argument_from_a_temporary() {
    // A spawn whose defaults are folded calls no code, so nothing moves
    // under its arguments and forwarding reaches them as before.
    let mut p = one_block(vec![
        copy(tmp(5, U8), abs(0xC000, U8)),
        copy(tmp(0, U8), tmp(5, U8)),
        spawn(vec![(2, tmp(0, U8))], None),
    ]);
    run(&mut p, Pass::Forward);
    assert_eq!(spawn_args(&p), vec![(2, tmp(5, U8))]);
}

#[test]
fn a_spawn_keeps_the_temporaries_its_arguments_and_the_rest_need() {
    // Kept 5; `T0` is its argument and nothing is read after: kept 1.
    let mut p = one_block(vec![
        copy(tmp(0, U8), abs(0xC000, U8)),
        spawn(vec![(2, tmp(0, U8))], Some(5)),
    ]);
    run(&mut p, Pass::Forward);
    assert!(matches!(
        script_ops(&p)[1],
        Op::Spawn {
            live_temps: Some(1),
            ..
        }
    ));
    // `T3` read after it is kept too.
    let mut p = one_block(vec![
        copy(tmp(3, U8), abs(0xC000, U8)),
        spawn(vec![], Some(5)),
        copy(abs(0xC001, U8), tmp(3, U8)),
    ]);
    run(&mut p, Pass::Forward);
    assert!(matches!(
        script_ops(&p)[1],
        Op::Spawn {
            live_temps: Some(4),
            ..
        }
    ));
}

fn spawn_args(p: &Program) -> Vec<(u16, Operand)> {
    script_ops(p)
        .into_iter()
        .find_map(|op| match op {
            Op::Spawn { args, .. } => Some(args),
            _ => None,
        })
        .expect("the spawn stays")
}

#[test]
fn a_callee_that_spawns_keeps_its_live_temporaries_in_the_room_it_needs() {
    // The callee's spawn keeps 6 bytes of temporaries but names none; the
    // call keeps 4: inlined, the spawn would keep 10 of 8.
    let callee = routine(
        "spawner",
        vec![block(vec![spawn(vec![], Some(6))], Term::Return)],
        0xC100,
        1,
    );
    let mut p = program(vec![block(vec![call(0, 4)], Term::Return)], vec![callee]);
    run(&mut p, Pass::Inline);
    assert_eq!(script_ops(&p), vec![call(0, 4)]);
}
