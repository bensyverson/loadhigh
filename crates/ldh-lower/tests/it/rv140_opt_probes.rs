//! Review rv140's probes of c2d50f32 (review rv139 F1): at a routine's
//! `return`, every tracked frame byte live after some call of it is live,
//! in whatever frame (crates/ldh-opt/src/live.rs ▸ call_exits). The commit's
//! three probes and its chain cover the one-call and two-call shapes these
//! check in general: two callers of one callee where one reads the local
//! after the call, a local read only through a second callee (so no read of
//! it stands in the first caller's own code), and the other direction — a
//! store no caller reads must still be removed, or the fix would keep every
//! store and cost the pass its gain.

use ldh_ir::lir::{Block, Cond, Op, Operand, Program, Term};
use ldh_opt::{Passes, optimize};
use ldh_tables::Scalar::{self, U8};

use crate::opt_support::*;

/// The `var`s the probes read their result from.
const VARS: u16 = 0xC000;
/// Callee 1's frame: its `inout` pointer at +0.
const C1: u16 = 0xC100;
/// Callee 2's frame: its `inout` pointer at +0.
const C2: u16 = 0xC120;
/// Caller X's frame: a `ret` at +6, a local at +8.
const XF: u16 = 0xC140;
const X_RET: u16 = XF + 6;
const X_LOCAL: u16 = XF + 8;

fn ind(ptr: u16, ty: Scalar) -> Operand {
    Operand::Ind { ptr, offset: 0, ty }
}

/// Eighteen updates of a `var`, which keep a callee past the inliner's
/// sixteen ops, so it stays a call.
fn filler() -> Vec<Op> {
    (0..18)
        .map(|_| add(abs(VARS + 15, U8), abs(VARS + 15, U8), imm(1, U8)))
        .collect()
}

/// A callee that writes 7 through its pointer.
fn writer() -> ldh_ir::lir::Routine {
    let mut body = filler();
    body.push(copy(ind(C1, U8), imm(7, U8)));
    routine("writer", vec![block(body, Term::Return)], C1, 16)
}

/// A caller that sets its local, points `ptr` at `&local` and calls
/// `callee`, then copies the local into `ret` when it is given one.
fn caller(
    name: &str,
    frame: u16,
    local: u16,
    ret: Option<u16>,
    ptr: u16,
    callee: usize,
) -> ldh_ir::lir::Routine {
    let mut ops = vec![
        copy(abs(local, U8), imm(0, U8)),
        Op::Addr {
            dst: ptr,
            of: abs(local, U8),
        },
        call(callee, 0),
    ];
    if let Some(ret) = ret {
        ops.push(copy(abs(ret, U8), abs(local, U8)));
    }
    routine(name, vec![block(ops, Term::Return)], frame, 16)
}

// ---------------------------------------------------------------------------
// A small LIR interpreter, as rv139_probes.rs has.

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

/// `VARS`' sixteen bytes after script 0 runs once from zeroed memory.
fn state(p: &Program) -> Vec<u8> {
    let mut m = Machine {
        mem: vec![0; 0x10000],
        t: [0; 8],
    };
    let s = &p.scripts[0];
    m.run(p, &s.blocks, s.entry);
    m.mem[VARS as usize..VARS as usize + 16].to_vec()
}

fn script(ops: Vec<Op>) -> Vec<Block> {
    vec![block(ops, Term::Return)]
}

fn spec_forward() -> Passes {
    Passes::only(&[ldh_opt::Pass::Specialize, ldh_opt::Pass::Forward])
}

/// The two pass lists each probe runs.
fn passes() -> [(&'static str, Passes); 2] {
    [
        ("all", Passes::all()),
        ("specialize,forward", spec_forward()),
    ]
}

/// One callee, called twice from one caller that points its pointer at one
/// local both times (the shape specialization renames), where only the
/// first call's result is read after it. The callee's `return` leaves a
/// byte live when *some* call of it has a caller read it, so the read at
/// the first call must keep the store live at both.
#[test]
fn rv140_a_callees_store_survives_when_one_of_its_calls_reads_the_local() {
    // X's local set, `&local` passed and the callee called, the local read
    // out, then `&local` passed and the callee called again, unread.
    let p = program(
        script(vec![call(0, 0), copy(abs(VARS, U8), abs(X_RET, U8))]),
        vec![
            routine(
                "x",
                vec![block(
                    vec![
                        copy(abs(X_LOCAL, U8), imm(0, U8)),
                        Op::Addr {
                            dst: C1,
                            of: abs(X_LOCAL, U8),
                        },
                        call(1, 0),
                        copy(abs(X_RET, U8), abs(X_LOCAL, U8)),
                        Op::Addr {
                            dst: C1,
                            of: abs(X_LOCAL, U8),
                        },
                        call(1, 0),
                    ],
                    Term::Return,
                )],
                XF,
                16,
            ),
            writer(),
        ],
    );
    assert_eq!(state(&p)[0], 7, "the check itself");
    for (name, passes) in passes() {
        let mut q = p.clone();
        optimize(&mut q, &passes);
        assert_eq!(
            state(&q)[0],
            7,
            "{name}: the callee's store through X's `&local` is gone: {:#?}",
            q.routines
        );
    }
}

/// A local no caller's own code reads after the call: it is passed to a
/// second kept callee that reads it. Under specialization both pointers
/// name the caller's local, so the second callee's entry read is the only
/// read of it; the first callee's store must still survive.
#[test]
fn rv140_a_store_read_only_by_a_second_callee_survives() {
    let mut reader = filler();
    reader.push(copy(abs(VARS, U8), ind(C2, U8)));
    let p = program(
        script(vec![call(0, 0)]),
        vec![
            // Caller X: &local to callee 1, then &local to callee 2.
            routine(
                "x",
                vec![block(
                    vec![
                        copy(abs(X_LOCAL, U8), imm(0, U8)),
                        Op::Addr {
                            dst: C1,
                            of: abs(X_LOCAL, U8),
                        },
                        call(1, 0),
                        Op::Addr {
                            dst: C2,
                            of: abs(X_LOCAL, U8),
                        },
                        call(2, 0),
                    ],
                    Term::Return,
                )],
                XF,
                16,
            ),
            writer(),
            routine("reader", vec![block(reader, Term::Return)], C2, 16),
        ],
    );
    assert_eq!(state(&p)[0], 7, "the check itself");
    for (name, passes) in passes() {
        let mut q = p.clone();
        optimize(&mut q, &passes);
        assert_eq!(
            state(&q)[0],
            7,
            "{name}: the store only the second callee reads is gone: {:#?}",
            q.routines
        );
    }
}

/// The other direction: no caller reads the local after the call, so the
/// callee's store to it is dead and must still be swept. Keeping every
/// store into any caller's frame would pass the two probes above and cost
/// the pass its whole gain.
#[test]
fn rv140_a_store_no_caller_reads_is_still_removed() {
    let p = program(
        script(vec![call(0, 0)]),
        vec![caller("x", XF, X_LOCAL, None, C1, 1), writer()],
    );
    assert_eq!(state(&p)[0], 0, "the check itself");
    let mut q = p.clone();
    optimize(&mut q, &Passes::all());
    let stored = q
        .routines
        .iter()
        .flat_map(|r| &r.blocks)
        .flat_map(|b| &b.ops)
        .any(|op| {
            ldh_opt::ops::writes(op)
                .iter()
                .any(|w| matches!(w, Operand::Abs { address, .. } if *address == X_LOCAL))
        });
    assert!(!stored, "a store no caller reads stayed: {:#?}", q.routines);
    assert_eq!(state(&q)[0], 0);
}
