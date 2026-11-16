//! Review rv139's probes of ldh-opt's second round (leaf FBSMPU, commit
//! 92008e7f): specialization's place pointers against the frame a pointer
//! points into. Each probe runs hand-made LIR on a small LIR interpreter
//! before and after `optimize` and asserts the state it leaves agrees, so
//! a red probe is a finding.

use ldh_ir::lir::{Block, Cond, Op, Operand, Program, Term};
use ldh_opt::{Passes, optimize};
use ldh_tables::Scalar::{self, Bool, U8};

use crate::opt_support::*;

/// The `var`s the probes leave their results in.
const VARS: u16 = 0xC000;
/// The callee's frame: its `inout` pointer at +0.
const CALLEE: u16 = 0xC100;
/// The caller's frame: a `u8` `ret` at +6, a local at +8.
const CALLER: u16 = 0xC110;
const RET: u16 = CALLER + 6;
const LOCAL: u16 = CALLER + 8;

fn ind(ptr: u16, ty: Scalar) -> Operand {
    Operand::Ind { ptr, offset: 0, ty }
}

/// Eighteen updates of a `var`, which keep the callee past the inliner's
/// sixteen ops, so it stays a call.
fn filler() -> Vec<Op> {
    (0..18)
        .map(|_| add(abs(VARS + 15, U8), abs(VARS + 15, U8), imm(1, U8)))
        .collect()
}

/// The caller, routine 1: its local set, its address passed to the
/// callee's `inout`, the callee called, the local returned.
fn caller() -> ldh_ir::lir::Routine {
    routine(
        "caller",
        vec![block(
            vec![
                copy(abs(LOCAL, U8), imm(0, U8)),
                Op::Addr {
                    dst: CALLEE,
                    of: abs(LOCAL, U8),
                },
                call(0, 0),
                copy(abs(RET, U8), abs(LOCAL, U8)),
            ],
            Term::Return,
        )],
        CALLER,
        16,
    )
}

/// Script 0 calls the caller and stores what it returns in `VARS`.
fn with_callee(callee: Vec<Block>) -> Program {
    program(
        vec![block(
            vec![call(1, 0), copy(abs(VARS, U8), abs(RET, U8))],
            Term::Return,
        )],
        vec![routine("callee", callee, CALLEE, 16), caller()],
    )
}

/// F1: the callee writes through its `inout` pointer, which every call
/// points at one local of the caller's frame. Specialization renames the
/// write as that absolute place; forwarding then drops the caller's
/// `Addr`, whose pointer nothing reads any more, so the caller's frame is
/// private again, and the callee's next cleaning finds its write to it
/// dead at its `return` (a routine's `return` leaves only its own frame's
/// bytes a caller reads): the caller reads the value it stored before
/// the call. std.platformer's `touch_row` writing `&hit` loses `hit.exit`
/// and `hit.pickup` this way under `--passes specialize,forward`.
#[test]
fn rv139_a_callees_write_through_a_pointer_at_its_callers_local_stays() {
    let mut body = filler();
    body.push(copy(ind(CALLEE, U8), imm(7, U8)));
    let p = with_callee(vec![block(body, Term::Return)]);
    let init = [0u8; 16];
    assert_eq!(state_after(&p, &init)[0], 7, "the check itself");
    for passes in [
        Passes::all(),
        Passes::only(&[ldh_opt::Pass::Specialize, ldh_opt::Pass::Forward]),
    ] {
        let mut q = p.clone();
        optimize(&mut q, &passes);
        assert_eq!(
            state_after(&q, &init)[0],
            7,
            "{passes:?}: the callee's store through `&local` is gone: {:#?}",
            q.routines
        );
    }
}

/// F1, its other face: the callee sets the caller's `bool` through the
/// pointer from a byte's truth and tests it itself, so the set survives;
/// `truthy_only` sees only the callee's own truth test read the byte (the
/// caller's read after the return is not in the callee's exit, which
/// holds its own frame's bytes alone) and stores the byte it tested, 4,
/// where the `bool` is 1; the caller copies 4 out.
#[test]
fn rv139_a_bool_set_through_a_pointer_at_its_callers_local_stays_0_or_1() {
    let mut body = filler();
    body.push(Op::Set {
        dst: ind(CALLEE, Bool),
        cond: Cond::Truthy(abs(VARS + 2, U8)),
    });
    let callee = vec![
        block(
            body,
            Term::If {
                cond: Cond::Truthy(ind(CALLEE, Bool)),
                then: 1,
                otherwise: 2,
            },
        ),
        block(
            vec![add(abs(VARS + 3, U8), abs(VARS + 3, U8), imm(1, U8))],
            Term::Return,
        ),
        block(vec![], Term::Return),
    ];
    let p = with_callee(callee);
    let mut init = [0u8; 16];
    init[2] = 4;
    assert_eq!(state_after(&p, &init)[0], 1, "the check itself");
    let mut q = p.clone();
    optimize(&mut q, &Passes::all());
    assert_eq!(
        state_after(&q, &init)[0],
        1,
        "the `bool` the caller reads is not 0 or 1: {:#?}",
        q.routines
    );
}

/// F1 down a chain (fix139): the caller passes `&local` to a kept middle
/// routine, which passes its own pointer on to the kept callee that
/// writes through it. Specialization renames both pointers as the
/// caller's local, forwarding drops both `Addr`s, and the callee's store
/// must still be live at its `return`, through the middle routine's.
#[test]
fn rv139_a_write_through_a_pointer_passed_on_to_a_callers_local_stays() {
    const MIDDLE: u16 = 0xC120;
    let mut inner = filler();
    inner.push(copy(ind(CALLEE, U8), imm(7, U8)));
    let mut middle = filler();
    middle.extend([
        Op::Addr {
            dst: CALLEE,
            of: ind(MIDDLE, U8),
        },
        call(0, 0),
    ]);
    let top = vec![
        copy(abs(LOCAL, U8), imm(0, U8)),
        Op::Addr {
            dst: MIDDLE,
            of: abs(LOCAL, U8),
        },
        call(1, 0),
        copy(abs(RET, U8), abs(LOCAL, U8)),
    ];
    let p = program(
        vec![block(
            vec![call(2, 0), copy(abs(VARS, U8), abs(RET, U8))],
            Term::Return,
        )],
        vec![
            routine("callee", vec![block(inner, Term::Return)], CALLEE, 16),
            routine("middle", vec![block(middle, Term::Return)], MIDDLE, 16),
            routine("caller", vec![block(top, Term::Return)], CALLER, 16),
        ],
    );
    let init = [0u8; 16];
    assert_eq!(state_after(&p, &init)[0], 7, "the check itself");
    for passes in [
        Passes::all(),
        Passes::only(&[ldh_opt::Pass::Specialize, ldh_opt::Pass::Forward]),
    ] {
        let mut q = p.clone();
        optimize(&mut q, &passes);
        assert_eq!(
            state_after(&q, &init)[0],
            7,
            "{passes:?}: the store through the pointer passed on is gone: {:#?}",
            q.routines
        );
    }
}

// ---------------------------------------------------------------------------
// A small LIR interpreter for the ops these probes use.

struct Machine {
    mem: Vec<u8>,
    t: [u8; 8],
}

impl Machine {
    fn addr(&self, o: &Operand) -> u16 {
        match o {
            Operand::Abs { address, .. } => *address,
            Operand::Ind { ptr, offset, .. } => {
                let p = u16::from(self.mem[*ptr as usize])
                    | (u16::from(self.mem[*ptr as usize + 1]) << 8);
                p.wrapping_add(*offset)
            }
            other => panic!("no address for {other:?}"),
        }
    }

    fn get(&self, o: &Operand) -> u64 {
        let mut v = 0u64;
        for i in 0..o.ty().bytes() {
            let byte = match o {
                Operand::Imm { value, .. } => ((*value >> (8 * i)) & 0xFF) as u8,
                Operand::Tmp { index, .. } => self.t[*index as usize + i],
                _ => self.mem[self.addr(o) as usize + i],
            };
            v |= u64::from(byte) << (8 * i);
        }
        v
    }

    fn set(&mut self, o: &Operand, v: u64) {
        for i in 0..o.ty().bytes() {
            let byte = (v >> (8 * i)) as u8;
            match o {
                Operand::Tmp { index, .. } => self.t[*index as usize + i] = byte,
                _ => {
                    let at = self.addr(o) as usize + i;
                    self.mem[at] = byte;
                }
            }
        }
    }

    fn cond(&self, c: &Cond) -> bool {
        match c {
            Cond::Truthy(o) => self.get(o) != 0,
            Cond::Not(c) => !self.cond(c),
            other => panic!("no cond {other:?}"),
        }
    }

    fn run(&mut self, p: &Program, blocks: &[Block], entry: usize) {
        let mut b = entry;
        loop {
            for op in &blocks[b].ops {
                self.op(p, op);
            }
            b = match &blocks[b].term {
                Term::Goto(n) => *n,
                Term::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    if self.cond(cond) {
                        *then
                    } else {
                        *otherwise
                    }
                }
                Term::Return => return,
                other => panic!("no term {other:?}"),
            };
        }
    }

    fn op(&mut self, p: &Program, op: &Op) {
        let mask = |o: &Operand| (1u64 << (8 * o.ty().bytes())) - 1;
        match op {
            Op::Copy { dst, src } | Op::Cast { dst, src } => {
                let v = self.get(src) & mask(dst);
                self.set(dst, v);
            }
            Op::Bin {
                op: ldh_ir::lir::Arith::Add,
                dst,
                a,
                b,
            } => {
                let v = self.get(a).wrapping_add(self.get(b)) & mask(dst);
                self.set(dst, v);
            }
            Op::Set { dst, cond } => {
                let v = u64::from(self.cond(cond));
                self.set(dst, v);
            }
            Op::Addr { dst, of } => {
                let a = self.addr(of);
                self.mem[*dst as usize] = a as u8;
                self.mem[*dst as usize + 1] = (a >> 8) as u8;
            }
            Op::Call { routine, .. } => {
                let r = &p.routines[*routine];
                self.run(p, &r.blocks, r.entry);
            }
            other => panic!("no op {other:?}"),
        }
    }
}

/// The `var`s after script 0 runs once from `init`.
fn state_after(p: &Program, init: &[u8; 16]) -> Vec<u8> {
    let mut m = Machine {
        mem: vec![0; 0x10000],
        t: [0; 8],
    };
    m.mem[VARS as usize..VARS as usize + 16].copy_from_slice(init);
    let s = &p.scripts[0];
    m.run(p, &s.blocks, s.entry);
    m.mem[VARS as usize..VARS as usize + 16].to_vec()
}
