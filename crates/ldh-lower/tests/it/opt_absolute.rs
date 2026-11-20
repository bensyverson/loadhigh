//! ldh-opt's absolute addressing for owners at a fixed address (a research
//! candidate, rulings ▸ Ninety-second round 9) on hand-made LIR: a scene
//! script's field is the scene record's byte; a kind's with two slots,
//! and a script that walks a pool, keep their base.

use ldh_ir::lir::{Operand, Program, ScriptOwner, SlotGroup, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::U8;

use crate::opt_support::*;

fn absolute(p: &mut Program) {
    optimize(p, &Passes::only(&[Pass::Absolute]));
}

fn field(offset: u16) -> Operand {
    Operand::Base { offset, ty: U8 }
}

#[test]
fn a_field_of_a_scene_is_the_scene_records_byte() {
    let mut p = program(
        vec![block(vec![copy(field(2), field(3))], Term::Return)],
        vec![],
    );
    assert_eq!(p.scripts[0].owner, ScriptOwner::Scene(0));
    let rec = p.scenes[0].record;
    absolute(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![copy(abs(rec + 2, U8), abs(rec + 3, U8))]
    );
}

#[test]
fn what_keeps_its_base() {
    // Script 0 belongs to a kind of two slots; script 1, the scene's,
    // walks a pool; script 2, the scene's too, is rewritten, so the pass
    // ran.
    let ops = vec![copy(field(2), imm(1, U8))];
    let mut p = program(vec![block(ops.clone(), Term::Return)], vec![]);
    p.groups.push(SlotGroup {
        kind: 0,
        pool: Some("ps".into()),
        slots: vec![0xC300, 0xC310],
        first_index: 0,
        scenes: vec![0],
        order: None,
    });
    let mut walker = p.scripts[0].clone();
    walker.blocks = vec![
        block(
            ops.clone(),
            Term::ForPool {
                group: 0,
                body: 1,
                done: 1,
                snap: None,
            },
        ),
        block(vec![], Term::Return),
    ];
    let plain = p.scripts[0].clone();
    p.scripts[0].owner = ScriptOwner::Kind(0);
    p.scripts.truncate(1);
    p.scripts.push(walker);
    p.scripts.push(plain);
    let rec = p.scenes[0].record;
    absolute(&mut p);
    assert_eq!(p.scripts[0].blocks[0].ops, ops);
    assert_eq!(p.scripts[1].blocks[0].ops, ops);
    assert_eq!(
        p.scripts[2].blocks[0].ops,
        vec![copy(abs(rec + 2, U8), imm(1, U8))]
    );
}
