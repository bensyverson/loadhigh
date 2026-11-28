//! Review rv134's probes of ldh-opt (commit 34b6a2f5): inlining and
//! `forward` over hand-made LIR, and a differential check that runs random
//! LIR, made under the lowering's conventions, on a small LIR interpreter
//! before and after `optimize` and compares the state it leaves. Each
//! probe asserts what the passes must keep, so a red probe is a finding.

use ldh_ir::lir::{
    Arith, ArrayAt, Block, Compare, Cond, FrameSpan, Op, Operand, Program, Routine, Term,
};
use ldh_opt::{Passes, optimize};
use ldh_tables::Scalar::{self, U8, U16};

use crate::opt_support::*;

// ---------------------------------------------------------------------------
// Hand-made probes.

/// F1 (latent): `coalesce` moves a store to a `var` array's element from
/// the copy to the value's def, past a `LoadAt` of the same array between
/// them. `LoadAt` reads the array's bytes, which are not its operands, so
/// `in_range_ok` sees no operand touching the destination; with the store
/// moved, the load reads the new element where it read the old one.
/// Not reachable from source today: an element is a copy's destination
/// only through `&a[k]` forwarded from `rarg`, which the lowering refuses
/// for an array read at a computed index, and D-EXCLUSIVITY refuses the
/// read beside it in one call.
#[test]

fn rv134_a_store_to_an_array_element_stays_after_a_load_of_that_array() {
    const ARR: u16 = 0xC040;
    let mut p = program(
        vec![block(
            vec![
                // t1 = n + 1; t2 = arr[t0]; arr[0] = t1; out = t2
                add(tmp(1, U8), abs(0xC000, U8), imm(1, U8)),
                Op::LoadAt {
                    dst: tmp(2, U8),
                    array: ArrayAt::Ram(ARR),
                    index: tmp(0, U8),
                },
                copy(abs(ARR, U8), tmp(1, U8)),
                copy(abs(0xC001, U8), tmp(2, U8)),
            ],
            Term::Return,
        )],
        vec![],
    );
    optimize(&mut p, &Passes::all());
    let ops = script_ops(&p);
    let load = ops
        .iter()
        .position(|o| matches!(o, Op::LoadAt { .. }))
        .expect("the load stays");
    let first_store = ops
        .iter()
        .position(|o| ldh_opt::ops::writes(o).contains(&abs(ARR, U8)))
        .expect("the element's store stays");
    assert!(
        first_store > load,
        "the element is written before the load reads its array: {ops:#?}"
    );
}

// ---------------------------------------------------------------------------
// A differential check: random LIR under the lowering's conventions, run
// before and after every pass.

/// The `var`s the random programs keep state in, and where pointers point.
const VARS: u16 = 0xC000;
const NVARS: u16 = 16;
/// Routine `r`'s frame: four u8 arguments at +0, a pointer at +4, a u16
/// `ret` at +6, four u8 locals at +8 and a u16 local at +12.
const FRAMES: u16 = 0xC100;
const ARG: u16 = 0;
const PTR: u16 = 4;
const RET: u16 = 6;
const LOC8: u16 = 8;
const LOC16: u16 = 12;

fn frame_of(r: usize) -> u16 {
    FRAMES + 16 * r as u16
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

#[derive(Clone, Copy)]
struct Spec {
    nargs: u16,
    ptr: bool,
    /// The constant every call passes as argument 0, when it has one: what
    /// specialization reads as a constant (r7pass2).
    konst: Option<u8>,
    /// Its pointer points at a ROM record every call passes (`AddrData`),
    /// read and never written: a top-level `let` record (r7pass2).
    rom: bool,
    /// Every call of it, all from routine `r + 1`, points its pointer at
    /// that caller's four `u8` locals, a record it writes whole before
    /// the call (as `var hit = Hit()` does), and it is past the inliner's
    /// ops, so it stays a call: specialization makes its writes through
    /// the pointer stores into its caller's frame (rv139 F1).
    pinned: bool,
}

/// Routine `r`'s ROM record, which every call of it passes when its spec
/// says `rom`; at least eight bytes, so a read through a pointer two bytes
/// in reaches no further than its end.
fn rom_of(r: usize) -> Vec<u8> {
    (0..8)
        .map(|i| (r as u8).wrapping_mul(31).wrapping_add(i * 7))
        .collect()
}

/// What the code being made may read: its arguments, the locals and `ret`
/// written on every path so far, and the `let`s in temporaries.
#[derive(Clone)]
struct Scope {
    loc8: Vec<u16>,
    loc16: bool,
    ret: bool,
    lets: Vec<Operand>,
    let_bytes: u8,
}

struct Maker<'a> {
    rng: &'a mut Rng,
    blocks: Vec<Block>,
    cur: usize,
    own: Option<(usize, Spec)>,
    callees: &'a [Spec],
    ops: usize,
    /// The unit's loop counter's `var`, outside the compared ones.
    counter: u16,
    looping: bool,
    /// Whether the code may `emit` (all but the handler, script 1).
    emits: bool,
}

impl Maker<'_> {
    fn push(&mut self, op: Op) {
        self.blocks[self.cur].ops.push(op);
        self.ops += 1;
    }

    fn new_block(&mut self) -> usize {
        self.blocks.push(block(vec![], Term::Return));
        self.blocks.len() - 1
    }

    fn var(&mut self, ty: Scalar) -> Operand {
        let a = if ty == U16 {
            VARS + 2 * self.rng.below((NVARS / 2) as usize) as u16
        } else {
            VARS + self.rng.below(NVARS as usize) as u16
        };
        abs(a, ty)
    }

    /// A field at the base, which the interpreter puts at the `var`s, so
    /// it aliases them as an owner's field aliases a single actor's.
    fn base(&mut self, ty: Scalar) -> Operand {
        let offset = if ty == U16 {
            2 * self.rng.below((NVARS / 2) as usize) as u16
        } else {
            self.rng.below(NVARS as usize) as u16
        };
        Operand::Base { offset, ty }
    }

    fn own_frame(&self) -> Option<u16> {
        self.own.map(|(r, _)| frame_of(r))
    }

    fn src(&mut self, ty: Scalar, s: &Scope, imm_ok: bool) -> Operand {
        loop {
            match self.rng.below(8) {
                7 => return self.base(ty),
                0 if imm_ok => return imm(self.rng.below(256) as i64, ty),
                1 | 2 => return self.var(ty),
                3 => {
                    if let Some(l) = s.lets.iter().rfind(|l| l.ty() == ty).cloned() {
                        return l;
                    }
                }
                4 => {
                    if let (Some(f), Some((_, spec))) = (self.own_frame(), self.own)
                        && ty == U8
                        && spec.nargs > 0
                    {
                        let i = self.rng.below(spec.nargs as usize) as u16;
                        return abs(f + ARG + i, U8);
                    }
                }
                5 => {
                    if let Some(f) = self.own_frame() {
                        if ty == U8 && !s.loc8.is_empty() {
                            let l = s.loc8[self.rng.below(s.loc8.len())];
                            return abs(f + l, U8);
                        }
                        if ty == U16 && s.loc16 {
                            return abs(f + LOC16, U16);
                        }
                        if ty == U16 && s.ret {
                            return abs(f + RET, U16);
                        }
                    }
                }
                6 => {
                    if let (Some(f), Some((_, spec))) = (self.own_frame(), self.own)
                        && spec.ptr
                    {
                        let off = if ty == U16 {
                            2 * self.rng.below(2)
                        } else {
                            self.rng.below(4)
                        };
                        return Operand::Ind {
                            ptr: f + PTR,
                            offset: off as u16,
                            ty,
                        };
                    }
                }
                _ => {}
            }
        }
    }

    /// A place to assign, and what writing it adds to the scope.
    fn dst(&mut self, ty: Scalar, s: &mut Scope) -> Operand {
        loop {
            match self.rng.below(7) {
                6 => return self.base(ty),
                0 | 1 => return self.var(ty),
                2 => {
                    if let Some(f) = self.own_frame() {
                        if ty == U8 {
                            let l = LOC8 + self.rng.below(4) as u16;
                            if !s.loc8.contains(&l) {
                                s.loc8.push(l);
                            }
                            return abs(f + l, U8);
                        }
                        s.loc16 = true;
                        return abs(f + LOC16, U16);
                    }
                }
                3 => {
                    if let Some(f) = self.own_frame()
                        && ty == U16
                    {
                        s.ret = true;
                        return abs(f + RET, U16);
                    }
                }
                4 => {
                    if let (Some(f), Some((_, spec))) = (self.own_frame(), self.own)
                        && spec.ptr
                        && !spec.rom
                    {
                        let off = if ty == U16 {
                            2 * self.rng.below(2)
                        } else {
                            self.rng.below(4)
                        };
                        return Operand::Ind {
                            ptr: f + PTR,
                            offset: off as u16,
                            ty,
                        };
                    }
                }
                5 if self.rng.chance(50) => {
                    // An existing temporary local assigned again.
                    if let Some(l) = s.lets.iter().rfind(|l| l.ty() == ty).cloned() {
                        return l;
                    }
                }
                _ => {
                    // A new `let`, kept in a temporary while the scope lasts.
                    let w = ty.bytes() as u8;
                    if s.let_bytes + w <= 4 {
                        let t = tmp(s.let_bytes, ty);
                        s.let_bytes += w;
                        s.lets.push(t.clone());
                        return t;
                    }
                }
            }
        }
    }

    fn arith(&mut self) -> Arith {
        [Arith::Add, Arith::Sub, Arith::And, Arith::Or, Arith::Xor][self.rng.below(5)]
    }

    fn assign(&mut self, s: &mut Scope) {
        let ty = if self.rng.chance(30) { U16 } else { U8 };
        // Sources first, from the scope before the write (a new `let` is
        // not readable in its own initializer), then the destination; the
        // expression temporary sits above every `let`.
        let a = self.src(ty, s, false);
        let b = self.src(ty, s, true);
        let other_ty = if ty == U8 { U16 } else { U8 };
        // A constant where the backend takes none (a cast's source, a
        // compare's first operand, an expression temporary's start), as
        // inlining and specialization leave them for folding (r7pass2).
        let other = self.src(other_ty, s, true);
        let a8 = self.src(U8, s, true);
        let start = self.src(ty, s, true);
        let b8 = self.src(U8, s, true);
        let pattern = self.rng.below(5);
        let d = self.dst(ty, s);
        let t = tmp(s.let_bytes, ty);
        match pattern {
            0 => self.push(copy(d, a)),
            1 => {
                let op = self.arith();
                self.push(Op::Bin { op, dst: d, a, b })
            }
            2 => {
                // Through an expression temporary, updated in place.
                let op = self.arith();
                self.push(copy(t.clone(), start));
                self.push(Op::Bin {
                    op,
                    dst: t.clone(),
                    a: t.clone(),
                    b,
                });
                if self.rng.chance(50) {
                    let left = self.rng.chance(50);
                    let n = 1 + self.rng.below(3) as u8;
                    self.push(Op::Shift {
                        dst: t.clone(),
                        left,
                        n,
                    });
                }
                if d != t {
                    self.push(copy(d, t));
                }
            }
            3 => {
                // A widening or narrowing through a temporary.
                self.push(Op::Cast {
                    dst: t.clone(),
                    src: other,
                });
                if d != t {
                    self.push(copy(d, t));
                }
            }
            _ => {
                let t8 = tmp(t_index(&t), U8);
                // A truth test too, whose set forwarding may make a copy
                // when only truth tests read it (r7pass2).
                let cond = if self.rng.chance(40) {
                    Cond::Truthy(b8)
                } else {
                    Cond::Compare {
                        op: Compare::Lt,
                        a: a8,
                        b: b8,
                    }
                };
                self.push(Op::Set {
                    dst: t8.clone(),
                    cond,
                });
                if ty == U8 {
                    if d != t8 {
                        self.push(copy(d, t8));
                    }
                } else {
                    self.push(Op::Cast {
                        dst: t.clone(),
                        src: t8,
                    });
                    if d != t {
                        self.push(copy(d, t));
                    }
                }
            }
        }
    }

    fn call(&mut self, s: &mut Scope) {
        if self.emits && self.rng.chance(20) {
            // The handler runs other code: any temporary past the kept
            // ones, any frame and any state may change.
            return self.push(Op::Emit {
                event: 0,
                via: ldh_ir::lir::EmitVia::Direct(0),
                live_temps: s.let_bytes,
                tear: false,
            });
        }
        if self.callees.is_empty() {
            return self.assign(s);
        }
        // A pinned callee is called only by the routine just after it.
        let me = self.own.map(|(r, _)| r);
        let eligible: Vec<usize> = (0..self.callees.len())
            .filter(|&c| !self.callees[c].pinned || me == Some(c + 1))
            .collect();
        if eligible.is_empty() {
            return self.assign(s);
        }
        let c = eligible[self.rng.below(eligible.len())];
        let spec = self.callees[c];
        let f = frame_of(c);
        // The pinned record, written whole first: the callee may read any
        // byte of it.
        let pinned = self.own_frame().filter(|_| spec.pinned).map(|own| {
            for l in LOC8..LOC8 + 4 {
                let v = self.src(U8, s, true);
                self.push(copy(abs(own + l, U8), v));
                if !s.loc8.contains(&l) {
                    s.loc8.push(l);
                }
            }
            own + LOC8
        });
        // Every argument evaluated before the first store (calls.rs).
        let mut args = Vec::new();
        for i in 0..spec.nargs {
            args.push(match spec.konst {
                Some(k) if i == 0 => imm(i64::from(k), U8),
                _ => self.src(U8, s, true),
            });
        }
        let own = self.own;
        let place = if let Some(record) = pinned {
            Some(abs(record, U8))
        } else if spec.rom {
            // The record itself, or the caller's own record passed on.
            Some(match own {
                Some((r, sp)) if sp.rom && self.rng.chance(40) => Operand::Ind {
                    ptr: frame_of(r) + PTR,
                    offset: 0,
                    ty: U8,
                },
                _ => Operand::Imm { value: 0, ty: U8 },
            })
        } else if spec.ptr {
            let own_ptr = own
                .filter(|(_, sp)| sp.ptr && !sp.rom)
                .map(|(r, _)| frame_of(r));
            Some(match own_ptr {
                Some(p) if self.rng.chance(50) => Operand::Ind {
                    ptr: p + PTR,
                    offset: 2 * self.rng.below(2) as u16,
                    ty: U8,
                },
                // A local of the caller's own frame, already written, by
                // address: the frame is exposed from it up (r7pass2).
                _ if !s.loc8.is_empty() && own.is_some() && self.rng.chance(30) => {
                    let l = s.loc8[self.rng.below(s.loc8.len())];
                    abs(self.own_frame().unwrap_or(0) + l, U8)
                }
                _ if self.rng.chance(30) => Operand::Base {
                    offset: self.rng.below(12) as u16,
                    ty: U8,
                },
                _ => abs(VARS + self.rng.below(12) as u16, U8),
            })
        } else {
            None
        };
        for (i, a) in args.into_iter().enumerate() {
            self.push(copy(abs(f + ARG + i as u16, U8), a));
        }
        match place {
            Some(Operand::Imm { .. }) => self.push(Op::AddrData {
                dst: f + PTR,
                bytes: rom_of(c),
            }),
            Some(of) => self.push(Op::Addr { dst: f + PTR, of }),
            None => {}
        }
        self.push(call(c, s.let_bytes));
        if self.rng.chance(70) {
            let d = self.dst(U16, s);
            self.push(copy(d, abs(f + RET, U16)));
        }
        // What the callee left in the pinned record, read back.
        if let Some(record) = pinned
            && self.rng.chance(70)
        {
            let d = self.var(U8);
            let at = record + self.rng.below(4) as u16;
            self.push(copy(d, abs(at, U8)));
        }
    }

    fn branch(&mut self, s: &mut Scope, depth: u32) {
        let a = self.src(U8, s, false);
        let b = self.src(U8, s, true);
        let (then, other, join) = (self.new_block(), self.new_block(), self.new_block());
        self.blocks[self.cur].term = Term::If {
            cond: if self.rng.chance(30) {
                Cond::Truthy(a)
            } else {
                Cond::Compare {
                    op: Compare::Lt,
                    a,
                    b,
                }
            },
            then,
            otherwise: other,
        };
        for arm in [then, other] {
            self.cur = arm;
            let mut inner = s.clone();
            let n = 1 + self.rng.below(3);
            self.stmts(&mut inner, n, depth + 1);
            self.blocks[self.cur].term = Term::Goto(join);
        }
        self.cur = join;
    }

    /// A do-while loop of one to three turns on the unit's counter.
    fn looped(&mut self, s: &mut Scope, depth: u32) {
        let cnt = abs(self.counter, U8);
        self.push(copy(cnt.clone(), imm(0, U8)));
        let head = self.new_block();
        self.blocks[self.cur].term = Term::Goto(head);
        self.cur = head;
        self.looping = true;
        let mut inner = s.clone();
        let n = 1 + self.rng.below(3);
        self.stmts(&mut inner, n, depth + 1);
        self.looping = false;
        // Lets made in the body end with it; lets assigned in it go on.
        self.push(add(cnt.clone(), cnt.clone(), imm(1, U8)));
        let turns = 1 + self.rng.below(3) as i64;
        let exit = self.new_block();
        self.blocks[self.cur].term = Term::If {
            cond: Cond::Compare {
                op: Compare::Lt,
                a: cnt,
                b: imm(turns, U8),
            },
            then: head,
            otherwise: exit,
        };
        self.cur = exit;
    }

    fn stmts(&mut self, s: &mut Scope, n: usize, depth: u32) {
        for _ in 0..n {
            match self.rng.below(13) {
                12 => {
                    // A store at a computed index: state no operand names.
                    let index = self.src(U8, s, false);
                    let src = self.src(U8, s, false);
                    self.push(Op::StoreAt {
                        array: VARS + 8,
                        index,
                        src,
                    });
                }
                0..=4 => self.assign(s),
                5..=7 => self.call(s),
                8 | 9 if depth < 2 => self.branch(s, depth),
                10 | 11 if depth < 2 && !self.looping => self.looped(s, depth),
                _ => self.assign(s),
            }
        }
    }
}

fn t_index(o: &Operand) -> u8 {
    match o {
        Operand::Tmp { index, .. } => *index,
        _ => unreachable!(),
    }
}

/// A random program: routines bottom up (each calls only those before
/// it), then script 0, which calls any.
fn random_program(seed: u64) -> Program {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let nroutines = 1 + rng.below(4);
    let mut specs = Vec::new();
    let mut routines = Vec::new();
    for r in 0..nroutines {
        let nargs = rng.below(4) as u16;
        let ptr = rng.chance(50);
        let konst = (nargs > 0 && rng.chance(50)).then(|| rng.below(256) as u8);
        let rom = ptr && rng.chance(40);
        let pinned = ptr && !rom && r + 1 < nroutines && rng.chance(50);
        let spec = Spec {
            nargs,
            ptr,
            konst,
            rom,
            pinned,
        };
        let callees = specs.clone();
        let mut m = Maker {
            rng: &mut rng,
            blocks: vec![block(vec![], Term::Return)],
            cur: 0,
            own: Some((r, spec)),
            callees: &callees,
            ops: 0,
            counter: 0xC030 + r as u16,
            looping: false,
            emits: true,
        };
        let mut s = Scope {
            loc8: Vec::new(),
            loc16: false,
            ret: false,
            lets: Vec::new(),
            let_bytes: 0,
        };
        let n = 1 + m.rng.below(5);
        m.stmts(&mut s, n, 0);
        if spec.pinned {
            // Past the inliner's ops, then often a store through the
            // pointer, a copy or a `bool` set from a byte's truth.
            while m.ops <= ldh_opt::INLINE_OPS {
                m.assign(&mut s);
            }
            if m.rng.chance(70) {
                let at = |ty| Operand::Ind {
                    ptr: frame_of(r) + PTR,
                    offset: 0,
                    ty,
                };
                if m.rng.chance(50) {
                    let b8 = m.src(U8, &s, true);
                    m.push(Op::Set {
                        dst: at(Scalar::Bool),
                        cond: Cond::Truthy(b8),
                    });
                } else {
                    let v = m.src(U8, &s, true);
                    m.push(copy(at(U8), v));
                }
            }
        }
        // `ret` written on every path last, so a caller's read has a value.
        let v = m.src(U16, &s, true);
        m.push(copy(abs(frame_of(r) + RET, U16), v));
        let blocks = m.blocks;
        routines.push(Routine {
            name: format!("r{r}"),
            entry: 0,
            blocks,
            frame: Some(FrameSpan {
                address: frame_of(r),
                bytes: 16,
            }),
            first_ptr: None,
        });
        specs.push(spec);
    }
    let mut m = Maker {
        rng: &mut rng,
        blocks: vec![block(vec![], Term::Return)],
        cur: 0,
        own: None,
        callees: &specs,
        ops: 0,
        counter: 0xC02F,
        looping: false,
        emits: true,
    };
    let mut s = Scope {
        loc8: Vec::new(),
        loc16: false,
        ret: false,
        lets: Vec::new(),
        let_bytes: 0,
    };
    let n = 2 + m.rng.below(8);
    m.stmts(&mut s, n, 0);
    let blocks = m.blocks;
    // Script 1, the handler every `emit` runs.
    let mut h = Maker {
        rng: &mut rng,
        blocks: vec![block(vec![], Term::Return)],
        cur: 0,
        own: None,
        // No calls, since routines `emit` and the handler would recur.
        callees: &[],
        ops: 0,
        counter: 0xC02E,
        looping: false,
        emits: false,
    };
    let mut hs = Scope {
        loc8: Vec::new(),
        loc16: false,
        ret: false,
        lets: Vec::new(),
        let_bytes: 0,
    };
    let n = 1 + h.rng.below(4);
    h.stmts(&mut hs, n, 0);
    let handler = h.blocks;
    let mut p = program(blocks, routines);
    // The scripts are the scene's, whose base the machine puts at the `var`s:
    // the scene record is there, as absolute addressing reads it (r7pass2).
    p.scenes[0].record = VARS;
    let mut script = p.scripts[0].clone();
    script.name = "handler".into();
    script.blocks = handler;
    p.scripts.truncate(1);
    p.scripts.push(script);
    p
}

/// A LIR interpreter for the ops the random programs use.
struct Machine {
    mem: Vec<u8>,
    t: [u8; 8],
    /// Each ROM record's address (from `ROM`), by its bytes.
    roms: Vec<(Vec<u8>, u16)>,
}

/// Where the machine keeps the ROM records `AddrData` points at.
const ROM: u16 = 0xD000;

impl Machine {
    fn addr(&self, o: &Operand) -> u16 {
        match o {
            Operand::Abs { address, .. } => *address,
            Operand::Base { offset, .. } => VARS + offset,
            Operand::Ind { ptr, offset, .. } => self.rd16(*ptr).wrapping_add(*offset),
            other => panic!("no address for {other:?}"),
        }
    }
    fn rd16(&self, a: u16) -> u16 {
        u16::from(self.mem[a as usize]) | (u16::from(self.mem[a as usize + 1]) << 8)
    }
    fn get(&self, o: &Operand) -> u64 {
        let n = o.ty().bytes();
        let mut v = 0u64;
        for i in 0..n {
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
        let n = o.ty().bytes();
        let at = match o {
            Operand::Tmp { .. } => 0,
            _ => self.addr(o),
        };
        for i in 0..n {
            let byte = ((v >> (8 * i)) & 0xFF) as u8;
            match o {
                Operand::Tmp { index, .. } => self.t[*index as usize + i] = byte,
                _ => self.mem[at as usize + i] = byte,
            }
        }
    }
    /// After a call or `emit`: the kept temporaries restored, and every
    /// other one garbage, as the ROM promises nothing of them.
    fn keep(&mut self, saved: &[u8; 8], live_temps: u8) {
        for (i, (t, kept)) in self.t.iter_mut().zip(saved).enumerate() {
            *t = if i < live_temps as usize {
                *kept
            } else {
                0xA5 ^ (i as u8).wrapping_mul(37)
            };
        }
    }

    fn cond(&self, c: &Cond) -> bool {
        match c {
            Cond::Compare { op, a, b } => {
                let (x, y) = (self.get(a), self.get(b));
                match op {
                    Compare::Lt => x < y,
                    Compare::Le => x <= y,
                    Compare::Gt => x > y,
                    Compare::Ge => x >= y,
                    Compare::Eq => x == y,
                    Compare::Ne => x != y,
                }
            }
            Cond::Truthy(o) => self.get(o) != 0,
            Cond::Not(c) => !self.cond(c),
            Cond::Button { .. } => false,
        }
    }
    fn run(&mut self, p: &Program, blocks: &[Block], entry: usize, depth: u32) {
        assert!(depth < 16, "call depth");
        let mut b = entry;
        for _ in 0..10_000 {
            for op in &blocks[b].ops {
                self.op(p, op, depth);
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
        panic!("ran too long");
    }
    fn op(&mut self, p: &Program, op: &Op, depth: u32) {
        let mask = |o: &Operand| -> u64 {
            if o.ty().bytes() >= 8 {
                u64::MAX
            } else {
                (1u64 << (8 * o.ty().bytes())) - 1
            }
        };
        match op {
            Op::Copy { dst, src } => {
                let v = self.get(src);
                self.set(dst, v);
            }
            Op::Bin { op, dst, a, b } => {
                let (x, y) = (self.get(a), self.get(b));
                let v = match op {
                    Arith::Add => x.wrapping_add(y),
                    Arith::Sub => x.wrapping_sub(y),
                    Arith::And => x & y,
                    Arith::Or => x | y,
                    Arith::Xor => x ^ y,
                    other => panic!("no {other:?}"),
                } & mask(dst);
                self.set(dst, v);
            }
            Op::Cast { dst, src } => {
                let v = self.get(src) & mask(dst);
                self.set(dst, v);
            }
            Op::Set { dst, cond } => {
                let v = u64::from(self.cond(cond));
                self.set(dst, v);
            }
            Op::Shift { dst, left, n } => {
                let x = self.get(dst);
                let v = if *left { x << n } else { x >> n } & mask(dst);
                self.set(dst, v);
            }
            Op::Addr { dst, of } => {
                let a = self.addr(of);
                self.mem[*dst as usize] = a as u8;
                self.mem[*dst as usize + 1] = (a >> 8) as u8;
            }
            Op::AddrData { dst, bytes } => {
                let at = match self.roms.iter().find(|(b, _)| b == bytes) {
                    Some((_, at)) => *at,
                    None => {
                        let at = ROM + 16 * self.roms.len() as u16;
                        self.mem[at as usize..at as usize + bytes.len()].copy_from_slice(bytes);
                        self.roms.push((bytes.clone(), at));
                        at
                    }
                };
                self.mem[*dst as usize] = at as u8;
                self.mem[*dst as usize + 1] = (at >> 8) as u8;
            }
            Op::StoreAt { array, index, src } => {
                // The index kept within the array, before and after alike.
                let i = (self.get(index) & 7) as u16;
                let v = self.get(src);
                self.set(&abs(array + i, U8), v);
            }
            Op::LoadAt {
                dst,
                array: ArrayAt::Ram(at),
                index,
            } => {
                let i = self.get(index) as u16 * dst.ty().bytes() as u16;
                let src = abs(at.wrapping_add(i), dst.ty());
                let v = self.get(&src);
                self.set(dst, v);
            }
            Op::Call {
                routine,
                live_temps,
            } => {
                let saved = self.t;
                let r = &p.routines[*routine];
                self.run(p, &r.blocks, r.entry, depth + 1);
                self.keep(&saved, *live_temps);
            }
            Op::Emit { live_temps, .. } => {
                let saved = self.t;
                let h = &p.scripts[1];
                self.run(p, &h.blocks, h.entry, depth + 1);
                self.keep(&saved, *live_temps);
            }
            other => panic!("no op {other:?}"),
        }
    }
}

/// The `var`s after script 0 runs once from `init`.
fn state_after(p: &Program, init: &[u8]) -> Vec<u8> {
    let mut m = Machine {
        mem: vec![0; 0x10000],
        t: [0; 8],
        roms: Vec::new(),
    };
    m.mem[VARS as usize..(VARS + NVARS) as usize].copy_from_slice(init);
    let s = &p.scripts[0];
    m.run(p, &s.blocks, s.entry, 0);
    m.mem[VARS as usize..(VARS + NVARS) as usize].to_vec()
}

/// How many random programs each check runs: `RV134_SEEDS`, else 200
/// (a few seconds; 20,000 were run once in review).
fn seeds() -> u64 {
    std::env::var("RV134_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
}

fn differ(passes: &Passes, seeds: std::ops::Range<u64>) -> Vec<String> {
    let mut bad = Vec::new();
    for seed in seeds {
        let p = random_program(seed);
        let mut q = p.clone();
        optimize(&mut q, passes);
        let mut rng = Rng(seed ^ 0xDEAD_BEEF_1234_5678);
        for _ in 0..4 {
            let init: Vec<u8> = (0..NVARS).map(|_| rng.next() as u8).collect();
            let (want, got) = (state_after(&p, &init), state_after(&q, &init));
            if want != got {
                bad.push(format!(
                    "seed {seed}: init {init:?}\n want {want:?}\n  got {got:?}"
                ));
                break;
            }
        }
    }
    bad
}

/// The random programs run the same before and after every pass. Green
/// here is coverage, not proof: the programs keep the lowering's
/// conventions (a routine reads its own frame only after writing it, a
/// caller stores every argument right before the call and reads `ret`
/// right after, pointers point at `var`s, temporaries kept across a call
/// are `let`s below `live_temps`).
#[test]
#[ignore = "pre-release: about 1 s alone; random-program sweep; the per-pass sweeps stay warm"]
fn prerelease_rv134_random_programs_run_the_same_after_every_pass() {
    let bad = differ(&Passes::all(), 0..seeds());
    assert!(
        bad.is_empty(),
        "{} of {} differ; first:\n{}",
        bad.len(),
        seeds(),
        bad[0]
    );
}

/// The effect check (ldh-opt effects.rs) on the same programs: every
/// pass keeps each script's and routine's effects, in order.
#[test]
#[ignore = "pre-release: random-program sweep of the effect check; the examples and the oracle keep it warm"]
fn prerelease_rv134_random_programs_keep_their_effects_in_every_pass() {
    for seed in 0..seeds() {
        let mut p = random_program(seed);
        if let Err(v) = ldh_opt::optimize_checked(&mut p, &Passes::all()) {
            panic!("seed {seed}: {v}");
        }
    }
}

#[test]
fn rv134_random_programs_run_the_same_after_forwarding_alone() {
    let bad = differ(&Passes::only(&[ldh_opt::Pass::Forward]), 0..seeds());
    assert!(
        bad.is_empty(),
        "{} of {} differ; first:\n{}",
        bad.len(),
        seeds(),
        bad[0]
    );
}

#[test]
fn rv134_random_programs_run_the_same_after_inlining_alone() {
    let bad = differ(&Passes::only(&[ldh_opt::Pass::Inline]), 0..seeds());
    assert!(
        bad.is_empty(),
        "{} of {} differ; first:\n{}",
        bad.len(),
        seeds(),
        bad[0]
    );
}

#[test]
fn rv134_random_programs_run_the_same_after_specialization_and_folding() {
    let passes = Passes::only(&[ldh_opt::Pass::Specialize, ldh_opt::Pass::Fold]);
    let bad = differ(&passes, 0..seeds());
    assert!(
        bad.is_empty(),
        "{} of {} differ; first:\n{}",
        bad.len(),
        seeds(),
        bad[0]
    );
}

/// Specialization with forwarding alone, the pair that loses a kept
/// callee's stores into its caller's frame when nothing inlines (rv139
/// F1).
#[test]
#[ignore = "pre-release: about 0.7 s alone; random-program sweep; the single-pass and spec+fold sweeps stay warm"]
fn prerelease_rv134_random_programs_run_the_same_after_specialization_and_forwarding() {
    let passes = Passes::only(&[ldh_opt::Pass::Specialize, ldh_opt::Pass::Forward]);
    let bad = differ(&passes, 0..seeds());
    assert!(
        bad.is_empty(),
        "{} of {} differ; first:\n{}",
        bad.len(),
        seeds(),
        bad[0]
    );
}

/// A check of the check (rv139 F1): the generator makes kept callees
/// whose every call points their pointer at one local of their caller,
/// which specialization turns into places in that caller's frame (a
/// routine names a frame of a routine after it, which only calls it).
#[test]
fn rv134_the_random_programs_reach_stores_into_a_callers_frame() {
    let mut reached = 0;
    for seed in 0..300 {
        let mut q = random_program(seed);
        optimize(&mut q, &Passes::only(&[ldh_opt::Pass::Specialize]));
        let names_a_callers_frame = q.routines.iter().any(|r| {
            let own = r.frame.map_or(0, |f| f.address);
            r.blocks.iter().flat_map(|b| &b.ops).any(|op| {
                ldh_opt::ops::writes(op).iter().any(|w| {
                    matches!(w, Operand::Abs { address, .. }
                        if *address > own + 15 && *address < FRAMES + 16 * 8)
                })
            })
        });
        if names_a_callers_frame {
            reached += 1;
        }
    }
    assert!(reached > 20, "reached {reached} of 300");
}

/// A check of the check (r7pass2): the generator makes constants and ROM
/// records every call agrees on, and constants folding computes, so the
/// green tests exercise specialization and folding.
#[test]
fn rv134_the_random_programs_reach_specialization_and_folding() {
    let (mut specialized, mut folded) = (0, 0);
    for seed in 0..300 {
        let p = random_program(seed);
        let mut q = p.clone();
        optimize(&mut q, &Passes::only(&[ldh_opt::Pass::Specialize]));
        if q != p {
            specialized += 1;
        }
        let mut f = p.clone();
        optimize(&mut f, &Passes::only(&[ldh_opt::Pass::Fold]));
        if f != p {
            folded += 1;
        }
    }
    assert!(
        specialized > 60 && folded > 60,
        "specialized {specialized}, folded {folded} of 300"
    );
}

/// A check of the check: the generator makes routines the inliner takes
/// and code `forward` rewrites, so the green tests above exercise both.
#[test]
fn rv134_the_random_programs_reach_both_passes() {
    let (mut inlined, mut rewritten) = (0, 0);
    for seed in 0..300 {
        let p = random_program(seed);
        let mut q = p.clone();
        optimize(&mut q, &Passes::only(&[ldh_opt::Pass::Inline]));
        if q.routines.len() < p.routines.len() {
            inlined += 1;
        }
        let mut f = p.clone();
        optimize(&mut f, &Passes::only(&[ldh_opt::Pass::Forward]));
        if f != p {
            rewritten += 1;
        }
    }
    assert!(
        inlined > 100 && rewritten > 100,
        "inlined {inlined}, rewritten {rewritten} of 300"
    );
}

/// A check of the check: rewrites a pass must not make are seen. Keeping
/// no temporaries across calls, or dropping the store before each read
/// of a frame byte, changes what many of the random programs leave.
#[test]
fn rv134_the_check_sees_wrong_rewrites() {
    type Mutant = (&'static str, fn(&mut Op));
    let mutants: [Mutant; 2] = [
        ("calls keep nothing", |op| {
            if let Op::Call { live_temps, .. } | Op::Emit { live_temps, .. } = op {
                *live_temps = 0;
            }
        }),
        ("argument stores become no-ops", |op| {
            if let Op::Copy { dst, src } = op
                && matches!(dst, Operand::Abs { address, .. } if *address >= FRAMES)
            {
                *src = dst.clone();
            }
        }),
    ];
    for (name, mutate) in mutants {
        let mut seen = 0;
        for seed in 0..300 {
            let p = random_program(seed);
            let mut q = p.clone();
            for b in q
                .scripts
                .iter_mut()
                .flat_map(|s| &mut s.blocks)
                .chain(q.routines.iter_mut().flat_map(|r| &mut r.blocks))
            {
                b.ops.iter_mut().for_each(mutate);
            }
            let init: Vec<u8> = (0..NVARS as u8).map(|i| i.wrapping_mul(29)).collect();
            if state_after(&p, &init) != state_after(&q, &init) {
                seen += 1;
            }
        }
        assert!(seen > 8, "{name}: only {seen} of 300 differ");
    }
}

/// Writes the program of seed `RV134_SEED` before and after the passes
/// `RV134_PASSES` (default `all`) to `RV134_OUT` as JSON, for a failing
/// seed.
#[test]
#[ignore = "debug aid: RV134_SEED=n RV134_OUT=path"]
fn rv134_dump_a_seed() {
    let seed: u64 = std::env::var("RV134_SEED").unwrap().parse().unwrap();
    let passes =
        Passes::parse(&std::env::var("RV134_PASSES").unwrap_or_else(|_| "all".into())).unwrap();
    let p = random_program(seed);
    let mut q = p.clone();
    optimize(&mut q, &passes);
    let out = std::env::var("RV134_OUT").unwrap();
    for (name, prog) in [("before", &p), ("after", &q)] {
        let doc = serde_json::json!({"result": {"lir": prog}});
        std::fs::write(format!("{out}-{name}.json"), doc.to_string()).unwrap();
    }
}
