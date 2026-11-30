//! ldh-opt's cross-block step (across.rs; leaves 0NnAAF, xIvSHR): a copy
//! between private places, or a bool set from a button, whose every read
//! can read the source instead, is read in place across blocks and goes.
//! Each refusal is one thing that may change what some read sees; beside
//! each, a witness copy that must still go, so no refusal passes by the
//! step doing nothing.

use ldh_ir::Button;
use ldh_ir::ast::ButtonSet;
use ldh_ir::lir::{Arith, Block, Cond, Idle, MusicOp, Op, Operand, Program, Term, TextPiece};
use ldh_opt::{Pass, Passes, optimize_checked};
use ldh_tables::Scalar;
use ldh_tables::Scalar::{Bool, U8, U16};

use crate::opt_support::*;

fn forward(p: &mut Program) {
    // The template's trails name blocks of the script they had.
    for t in (p.scenes.iter_mut().flat_map(|s| &mut s.trails))
        .chain(p.kinds.iter_mut().flat_map(|k| &mut k.trails))
    {
        if matches!(t.idle, Idle::Block(_)) {
            t.idle = Idle::None;
        }
    }
    optimize_checked(p, &Passes::only(&[Pass::Forward])).unwrap_or_else(|v| panic!("{v}"));
}

fn if_var(then: usize, otherwise: usize) -> Term {
    if_on(Cond::Truthy(abs(0xC000, U8)), then, otherwise)
}

fn if_on(cond: Cond, then: usize, otherwise: usize) -> Term {
    Term::If {
        cond,
        then,
        otherwise,
    }
}

fn truthy(o: Operand) -> Cond {
    Cond::Truthy(o)
}

/// A value no copy fact holds: `dst = var + n`.
fn computed(dst: Operand, n: i64) -> Op {
    let ty = dst.ty();
    add(dst, abs(0xC000, ty), imm(n, ty))
}

fn button(set: ButtonSet, button: Button) -> Cond {
    Cond::Button { set, button }
}

fn routine_ops(p: &Program, r: usize) -> Vec<Vec<Op>> {
    p.routines[r].blocks.iter().map(|b| b.ops.clone()).collect()
}

fn terms(blocks: &[Block]) -> Vec<Term> {
    blocks.iter().map(|b| b.term.clone()).collect()
}

/// A program whose script calls routine 0 (`body`, frame $C120, 32 bytes)
/// and routine 1 (an empty callee, frame $C160).
fn one(body: Vec<Block>) -> Program {
    program(
        vec![block(vec![call(0, 0)], Term::Return)],
        vec![
            routine("body", body, 0xC120, 32),
            routine(
                "other",
                vec![block(
                    vec![copy(abs(0xC010, U8), abs(0xC160, U8))],
                    Term::Return,
                )],
                0xC160,
                8,
            ),
        ],
    )
}

/// `body` followed by a witness of its own: a copy whose read in a later
/// block can read the source. The witness must go, and `body` must be left
/// as written. The witness comes after the body, so no way from it crosses
/// what the body does, and is of temporaries, which no stored text spans.
fn only_the_witness_goes(mut body: Vec<Block>) {
    let first = body.len();
    for b in &mut body {
        if b.term == Term::Return {
            b.term = goto(first);
        }
    }
    let written = body.clone();
    let value = computed(tmp(6, U8), 9);
    body.push(block(
        vec![value.clone(), copy(tmp(7, U8), tmp(6, U8))],
        goto(first + 1),
    ));
    body.push(block(
        vec![
            copy(abs(0xC01E, U8), tmp(7, U8)),
            copy(abs(0xC01F, U8), tmp(6, U8)),
        ],
        Term::Return,
    ));
    let mut p = one(body);
    forward(&mut p);
    let mut expect: Vec<Vec<Op>> = written.iter().map(|b| b.ops.clone()).collect();
    expect.push(vec![value]);
    expect.push(vec![
        copy(abs(0xC01E, U8), tmp(6, U8)),
        copy(abs(0xC01F, U8), tmp(6, U8)),
    ]);
    assert_eq!(routine_ops(&p, 0), expect);
    assert_eq!(terms(&p.routines[0].blocks)[..first], terms(&written)[..]);
}

#[test]
fn a_returned_records_fields_are_read_in_place_across_blocks() {
    // `let hit = f()`, then `if hit.a { out = hit.b }`.
    let mut p = program(
        vec![
            block(
                vec![
                    call(0, 0),
                    copy(tmp(0, Bool), abs(0xC120, Bool)),
                    copy(tmp(1, U8), abs(0xC121, U8)),
                ],
                if_on(truthy(tmp(0, Bool)), 1, 2),
            ),
            block(vec![copy(abs(0xC010, U8), tmp(1, U8))], goto(2)),
            block(vec![], Term::Return),
        ],
        vec![routine(
            "f",
            vec![block(
                vec![
                    copy(abs(0xC120, Bool), abs(0xC000, Bool)),
                    copy(abs(0xC121, U8), abs(0xC001, U8)),
                ],
                Term::Return,
            )],
            0xC120,
            8,
        )],
    );
    let kept = routine_ops(&p, 0);
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![call(0, 0), copy(abs(0xC010, U8), abs(0xC121, U8))]
    );
    assert_eq!(
        p.scripts[0].blocks[0].term,
        if_on(truthy(abs(0xC120, Bool)), 1, 2)
    );
    assert_eq!(routine_ops(&p, 0), kept, "the result is still written");
}

#[test]
fn a_private_copy_is_read_from_its_source_in_later_blocks_and_in_a_loop() {
    let mut p = one(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(
            vec![add(abs(0xC011, U8), abs(0xC011, U8), abs(0xC123, U8))],
            if_var(1, 2),
        ),
        block(
            vec![
                copy(abs(0xC012, U8), abs(0xC123, U8)),
                copy(abs(0xC013, U8), abs(0xC122, U8)),
            ],
            Term::Return,
        ),
    ]);
    forward(&mut p);
    assert_eq!(
        routine_ops(&p, 0),
        vec![
            vec![computed(abs(0xC122, U8), 1)],
            vec![add(abs(0xC011, U8), abs(0xC011, U8), abs(0xC122, U8))],
            vec![
                copy(abs(0xC012, U8), abs(0xC122, U8)),
                copy(abs(0xC013, U8), abs(0xC122, U8)),
            ],
        ]
    );
}

#[test]
fn a_copy_of_a_temporary_into_a_local_reads_the_temporary() {
    let mut p = one(vec![
        block(
            vec![computed(tmp(0, U8), 1), copy(abs(0xC123, U8), tmp(0, U8))],
            goto(1),
        ),
        block(
            vec![
                copy(abs(0xC012, U8), abs(0xC123, U8)),
                copy(abs(0xC013, U8), tmp(0, U8)),
            ],
            Term::Return,
        ),
    ]);
    forward(&mut p);
    assert_eq!(
        routine_ops(&p, 0),
        vec![
            vec![computed(tmp(0, U8), 1)],
            vec![
                copy(abs(0xC012, U8), tmp(0, U8)),
                copy(abs(0xC013, U8), tmp(0, U8)),
            ],
        ]
    );
}

#[test]
fn a_bool_set_from_a_button_is_tested_on_the_button_across_blocks() {
    // `let jump = pressed.a; let held_on = !released.a` tested later.
    let pressed = button(ButtonSet::Pressed, Button::A);
    let released = Cond::Not(Box::new(button(ButtonSet::Released, Button::A)));
    let set = |a: u16, cond: &Cond| Op::Set {
        dst: abs(a, Bool),
        cond: cond.clone(),
    };
    let mut p = one(vec![
        block(vec![set(0xC122, &pressed), set(0xC123, &released)], goto(1)),
        block(vec![], if_on(truthy(abs(0xC122, Bool)), 2, 3)),
        block(
            vec![],
            if_on(Cond::Not(Box::new(truthy(abs(0xC123, Bool)))), 3, 3),
        ),
        block(vec![], if_on(truthy(abs(0xC122, Bool)), 4, 4)),
        block(vec![], Term::Return),
    ]);
    forward(&mut p);
    assert_eq!(routine_ops(&p, 0), vec![Vec::new(); 5]);
    let t = terms(&p.routines[0].blocks);
    assert_eq!(t[1], if_on(pressed.clone(), 2, 3));
    assert_eq!(t[2], if_on(Cond::Not(Box::new(released)), 3, 3));
    assert_eq!(t[3], if_on(pressed, 4, 4));
}

#[test]
fn a_button_bool_read_as_a_value_stays() {
    only_the_witness_goes(vec![
        block(
            vec![Op::Set {
                dst: abs(0xC122, Bool),
                cond: button(ButtonSet::Held, Button::Up),
            }],
            goto(1),
        ),
        block(
            vec![copy(abs(0xC011, Bool), abs(0xC122, Bool))],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_source_written_on_one_path_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            if_var(1, 2),
        ),
        block(
            vec![add(abs(0xC122, U8), abs(0xC122, U8), imm(1, U8))],
            goto(2),
        ),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC123, U8)),
                copy(abs(0xC012, U8), abs(0xC122, U8)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_source_written_in_part_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U16), 1),
                copy(abs(0xC124, U16), abs(0xC122, U16)),
            ],
            goto(1),
        ),
        block(vec![copy(abs(0xC123, U8), abs(0xC001, U8))], goto(2)),
        block(
            vec![
                copy(abs(0xC012, U16), abs(0xC124, U16)),
                copy(abs(0xC014, U16), abs(0xC122, U16)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_source_written_after_the_read_in_a_loop_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC123, U8)),
                add(abs(0xC122, U8), abs(0xC122, U8), imm(1, U8)),
            ],
            if_var(1, 2),
        ),
        block(vec![copy(abs(0xC012, U8), abs(0xC122, U8))], Term::Return),
    ]);
}

#[test]
fn a_call_or_another_barrier_between_keeps_the_copy() {
    for barrier in [
        call(1, 0),
        Op::TextCopy {
            dst: 0xC200,
            src: 0xC300,
        },
        // A replacing spawn runs the replaced member's `finally` bodies.
        Op::Recycle { group: 0 },
    ] {
        only_the_witness_goes(vec![
            block(
                vec![
                    computed(abs(0xC122, U8), 1),
                    copy(abs(0xC123, U8), abs(0xC122, U8)),
                ],
                goto(1),
            ),
            block(vec![barrier], goto(2)),
            block(
                vec![
                    copy(abs(0xC011, U8), abs(0xC123, U8)),
                    copy(abs(0xC012, U8), abs(0xC122, U8)),
                ],
                Term::Return,
            ),
        ]);
    }
}

#[test]
fn a_destination_written_again_on_one_path_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            if_var(1, 2),
        ),
        block(vec![copy(abs(0xC123, U8), imm(5, U8))], goto(2)),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC123, U8)),
                copy(abs(0xC012, U8), abs(0xC122, U8)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_read_some_way_reaches_without_the_copy_keeps_it() {
    only_the_witness_goes(vec![
        block(vec![computed(abs(0xC122, U8), 1)], if_var(1, 2)),
        block(vec![copy(abs(0xC123, U8), abs(0xC122, U8))], goto(2)),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC123, U8)),
                copy(abs(0xC012, U8), abs(0xC122, U8)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_read_of_part_of_the_destination_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U16), 1),
                copy(abs(0xC124, U16), abs(0xC122, U16)),
            ],
            goto(1),
        ),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC125, U8)),
                copy(abs(0xC012, U16), abs(0xC122, U16)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_destination_read_as_a_pointer_or_a_stored_text_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U16), 1),
                copy(abs(0xC124, U16), abs(0xC122, U16)),
            ],
            goto(1),
        ),
        block(
            vec![
                copy(
                    abs(0xC011, U8),
                    Operand::Ind {
                        ptr: 0xC124,
                        offset: 0,
                        ty: U8,
                    },
                ),
                // A read that could move, beside the one that cannot.
                copy(abs(0xC013, U16), abs(0xC124, U16)),
                copy(abs(0xC012, U16), abs(0xC122, U16)),
            ],
            Term::Return,
        ),
    ]);
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(
            vec![
                Op::Text {
                    address: 0x9800,
                    pieces: vec![TextPiece::Stored { address: 0xC123 }],
                    allow_tear: false,
                    run: None,
                },
                copy(abs(0xC013, U8), abs(0xC123, U8)),
                copy(abs(0xC012, U8), abs(0xC122, U8)),
            ],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_test_after_the_source_is_written_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC123, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(
            vec![add(abs(0xC122, U8), abs(0xC122, U8), imm(1, U8))],
            if_on(truthy(abs(0xC123, U8)), 2, 2),
        ),
        block(vec![copy(abs(0xC012, U8), abs(0xC122, U8))], Term::Return),
    ]);
}

#[test]
fn an_op_that_reads_the_destination_as_it_writes_the_source_keeps_the_copy() {
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U16), 1),
                copy(abs(0xC124, U16), abs(0xC122, U16)),
            ],
            goto(1),
        ),
        block(
            vec![
                copy(abs(0xC016, U16), abs(0xC122, U16)),
                Op::Bin {
                    op: Arith::Sub,
                    dst: abs(0xC122, U16),
                    a: abs(0xC010, U16),
                    b: abs(0xC124, U16),
                },
                copy(abs(0xC012, U16), abs(0xC122, U16)),
            ],
            goto(2),
        ),
        block(vec![copy(abs(0xC014, U16), abs(0xC122, U16))], Term::Return),
    ]);
}

#[test]
fn a_destination_the_caller_or_a_callee_reads_keeps_the_copy() {
    // $C120 is read by the script after the call: the routine's result.
    let mut p = one(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC120, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(
            vec![
                copy(abs(0xC011, U8), abs(0xC120, U8)),
                copy(abs(0xC012, U8), abs(0xC122, U8)),
            ],
            if_var(2, 2),
        ),
        block(vec![], Term::Return),
    ]);
    p.scripts[0].blocks[0]
        .ops
        .push(copy(abs(0xC013, U8), abs(0xC120, U8)));
    let written = routine_ops(&p, 0);
    forward(&mut p);
    assert_eq!(routine_ops(&p, 0), written);
    // $C160 is the callee's argument.
    only_the_witness_goes(vec![
        block(
            vec![
                computed(abs(0xC122, U8), 1),
                copy(abs(0xC160, U8), abs(0xC122, U8)),
            ],
            goto(1),
        ),
        block(vec![copy(abs(0xC011, U8), abs(0xC160, U8))], goto(2)),
        block(
            vec![call(1, 0), copy(abs(0xC012, U8), abs(0xC122, U8))],
            Term::Return,
        ),
    ]);
}

#[test]
fn a_temporary_read_dearer_stays_in_a_loop_or_past_six_reads() {
    // A temporary is a cycle cheaper a read than the result it copies, so
    // the copy stays where the reads would outrun it.
    only_the_witness_goes(vec![
        block(vec![copy(tmp(0, U8), abs(0xC120, U8))], goto(1)),
        block(vec![copy(abs(0xC011, U8), tmp(0, U8))], if_var(1, 2)),
        block(vec![], Term::Return),
    ]);
    let reads = |n: u16| -> Vec<Op> {
        (0..n)
            .map(|i| copy(abs(0xC040 + i, U8), tmp(0, U8)))
            .collect()
    };
    only_the_witness_goes(vec![
        block(vec![copy(tmp(0, U8), abs(0xC120, U8))], goto(1)),
        block(reads(7), Term::Return),
    ]);
    let mut p = one(vec![
        block(vec![copy(tmp(0, U8), abs(0xC120, U8))], goto(1)),
        block(reads(6), Term::Return),
    ]);
    forward(&mut p);
    assert_eq!(routine_ops(&p, 0)[0], vec![]);
}

#[test]
fn no_fact_crosses_a_walks_edge_and_a_unit_that_waits_is_left_alone() {
    // `from` ends the def's block, `then` the reads' block.
    let script = |from: Term, then: Term| {
        let mut p = program(
            vec![
                block(
                    vec![computed(tmp(0, U8), 1), copy(tmp(1, U8), tmp(0, U8))],
                    from,
                ),
                block(
                    vec![
                        copy(abs(0xC011, U8), tmp(1, U8)),
                        copy(abs(0xC012, U8), tmp(0, U8)),
                    ],
                    then,
                ),
                block(vec![], Term::Return),
            ],
            vec![],
        );
        let written = script_ops(&p);
        forward(&mut p);
        (written, script_ops(&p))
    };
    let (written, after) = script(goto(1), goto(2));
    assert_ne!(after, written, "the plain edge carries the copy");
    let walk = Term::ForPool {
        group: 0,
        body: 1,
        done: 2,
        snap: None,
    };
    for (from, then) in [(walk, goto(2)), (goto(1), Term::Yield { resume: 2 })] {
        let (written, after) = script(from, then);
        assert_eq!(after, written);
    }
}

#[test]
fn a_script_some_trail_enters_at_another_block_is_left_alone() {
    let mut p = program(
        vec![
            block(
                vec![computed(tmp(0, U8), 1), copy(tmp(1, U8), tmp(0, U8))],
                goto(1),
            ),
            block(
                vec![
                    copy(abs(0xC011, U8), tmp(1, U8)),
                    copy(abs(0xC012, U8), tmp(0, U8)),
                ],
                Term::Return,
            ),
        ],
        vec![],
    );
    let written = script_ops(&p);
    let mut entered = p.clone();
    forward(&mut p);
    assert_ne!(script_ops(&p), written);
    entered.scenes[0].trails[0].abort = Some(1);
    forward(&mut entered);
    assert_eq!(script_ops(&entered), written);
}

#[test]
fn a_state_place_is_not_forwarded_across_blocks() {
    only_the_witness_goes(vec![
        block(vec![copy(tmp(0, U8), abs(0xC001, U8))], goto(1)),
        block(vec![copy(abs(0xC011, U8), tmp(0, U8))], Term::Return),
    ]);
}

#[test]
fn a_songs_computed_number_is_a_read() {
    // `music play n` reads its operand: the temporary it was computed in is
    // not dead, and inlining moves it with the other temporaries.
    let play = |o: Operand| Op::Music(MusicOp::Play(o));
    let mut p = program(
        vec![block(
            vec![computed(tmp(0, U8), 1), play(tmp(0, U8))],
            Term::Return,
        )],
        vec![],
    );
    forward(&mut p);
    assert_eq!(
        script_ops(&p),
        vec![computed(tmp(0, U8), 1), play(tmp(0, U8))]
    );
    let mut op = play(tmp(0, U8));
    let mut seen = Vec::new();
    ldh_opt::ops::all_mut(&mut op, &mut |o| seen.push(o.clone()));
    assert_eq!(seen, vec![tmp(0, U8)]);
    let _: Scalar = U8;
}

#[test]
fn std_platformers_hit_and_buttons_are_read_where_they_are() {
    let source = include_str!("../../../../fixtures/programs/plat.ldh");
    let before = crate::support::lower_text("plat", source).unwrap_or_else(|e| panic!("{e}"));
    let mut after = before.clone();
    optimize_checked(&mut after, &Passes::all()).unwrap_or_else(|v| panic!("{v}"));
    let step = after
        .routines
        .iter()
        .find(|r| r.name == "platformer.step")
        .expect("step");
    let frame = step.frame.expect("a frame");
    let from_step = |o: &Operand| {
        matches!(o, Operand::Abs { address, .. }
            if *address >= frame.address && *address < frame.address + frame.bytes)
    };
    let hero = after
        .scripts
        .iter()
        .find(|s| s.name == "Hero.every frame")
        .expect("the hero's frame");
    let copies = hero
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Copy { dst: Operand::Tmp { .. }, src } if from_step(src)))
        .count();
    assert_eq!(copies, 0, "step's Hit is copied into temporaries");
    let control = after
        .routines
        .iter()
        .find(|r| r.name == "platformer.control")
        .expect("control");
    let edges = control
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter(|op| {
            matches!(
                op,
                Op::Set {
                    cond: Cond::Button {
                        set: ButtonSet::Pressed | ButtonSet::Released,
                        ..
                    },
                    ..
                }
            )
        })
        .count();
    assert_eq!(edges, 0, "pad()'s jump and short are built and read back");
}
