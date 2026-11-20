//! Review rv158's probes of ldh-opt's fold ▸ chain (06 Revision 610):
//! a differential check of the reassociation. Random straight-line
//! blocks of constant adds and subtracts over a small pool of places
//! (temporaries and absolute bytes, some sharing bytes, of one type or
//! two), broken now and then by a cast-free chain breaker, are run by a
//! byte-level model of the ROM's wrapping arithmetic before and after
//! the pass; every byte must end the same. Then the edge constants one
//! at a time: a signed type's most negative constant subtracted, `px`'s
//! 24-bit wrap, `u32`, and a long chain's loop bound.

use std::collections::HashMap;

use ldh_ir::lir::{Arith, Op, Operand, Program, Term};
use ldh_opt::{Pass, Passes, optimize};
use ldh_tables::Scalar::{self, I8, I16, I32, Px, U8, U16, U32};

use crate::opt_support::*;

/// A byte of the model's memory: (a temporary's, its index or address).
type Mem = HashMap<(bool, u32), u8>;

fn span(o: &Operand) -> Option<(bool, u32)> {
    match o {
        Operand::Tmp { index, .. } => Some((true, u32::from(*index))),
        Operand::Abs { address, .. } => Some((false, u32::from(*address))),
        _ => None,
    }
}

fn read(m: &Mem, o: &Operand) -> Option<i128> {
    if let Operand::Imm { value, .. } = o {
        return Some(i128::from(*value));
    }
    let (t, at) = span(o)?;
    let ty = o.ty();
    let mut raw: i128 = 0;
    for i in (0..ty.bytes() as u32).rev() {
        raw = (raw << 8) | i128::from(*m.get(&(t, at + i)).unwrap_or(&0));
    }
    Some(i128::from(ty.wrap(raw)))
}

fn write(m: &mut Mem, o: &Operand, v: i128) -> Option<()> {
    let (t, at) = span(o)?;
    for i in 0..o.ty().bytes() as u32 {
        m.insert((t, at + i), (v >> (8 * i)) as u8);
    }
    Some(())
}

/// The ops run on `m`: both operands read before the result is written,
/// as ldh-gb's rows do (overlapping places through hWide). None for an op
/// the model does not run.
fn run(ops: &[Op], m: &mut Mem) -> Option<()> {
    for op in ops {
        match op {
            Op::Copy { dst, src } => {
                let v = read(m, src)?;
                write(m, dst, v)?;
            }
            Op::Bin { op, dst, a, b } => {
                let (x, y) = (read(m, a)?, read(m, b)?);
                let r = match op {
                    Arith::Add => x + y,
                    Arith::Sub => x - y,
                    Arith::Xor => x ^ y,
                    _ => return None,
                };
                write(m, dst, i128::from(dst.ty().wrap(r)))?;
            }
            _ => return None,
        }
    }
    Some(())
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A constant of `ty`, often an extreme.
fn constant(r: &mut Rng, ty: Scalar) -> i64 {
    match r.below(6) {
        0 => ty.lo(),
        1 => ty.hi(),
        2 => 1,
        3 => -1i64.max(ty.lo()),
        _ => ty.wrap(i128::from(r.next() as i64)),
    }
}

/// A random block over places of `ty` (and, now and then, of `other`).
fn random_block(r: &mut Rng, ty: Scalar, other: Scalar) -> Vec<Op> {
    let w = ty.bytes() as u16;
    let mut pool = vec![
        tmp(0, ty),
        tmp(w as u8, ty),
        tmp(1, ty), // shares bytes with tmp 0 when wide
        tmp(2 * w as u8, ty),
        abs(0xC0A0, ty),
        abs(0xC0A0 + w, ty),
        abs(0xC0A1, ty), // shares bytes with 0xC0A0 when wide
    ];
    pool.dedup();
    let others = [tmp(0, other), abs(0xC0A0, other)];
    // Each absolute place written first from an unknown temporary, so no
    // pass reads it as a constant.
    let mut ops: Vec<Op> = Vec::new();
    for (i, p) in pool.iter().enumerate() {
        if let Operand::Abs { .. } = p {
            ops.push(copy(p.clone(), tmp(60 + 4 * i as u8, ty)));
        }
    }
    let n = 2 + r.below(6);
    for _ in 0..n {
        let pick = |r: &mut Rng| pool[r.below(pool.len() as u64) as usize].clone();
        let op = match r.below(10) {
            0 => {
                let o = others[r.below(2) as usize].clone();
                Op::Bin {
                    op: Arith::Add,
                    dst: o.clone(),
                    a: o,
                    b: imm(constant(r, other), other),
                }
            }
            1 => Op::Bin {
                op: Arith::Xor,
                dst: pick(r),
                a: pick(r),
                b: imm(constant(r, ty), ty),
            },
            2 => Op::Bin {
                op: Arith::Add,
                dst: pick(r),
                a: pick(r),
                b: pick(r),
            },
            k => {
                let dst = pick(r);
                // Mostly chain on the last op's destination.
                let a = match ops.last() {
                    Some(Op::Bin { dst: d, .. }) if k < 8 && d.ty() == ty => d.clone(),
                    _ => pick(r),
                };
                Op::Bin {
                    op: if r.below(2) == 0 {
                        Arith::Add
                    } else {
                        Arith::Sub
                    },
                    dst,
                    a,
                    b: imm(constant(r, ty), ty),
                }
            }
        };
        ops.push(op);
    }
    ops
}

fn passed(ops: &[Op], passes: &Passes) -> Vec<Op> {
    let mut p: Program = program(vec![block(ops.to_vec(), Term::Return)], vec![]);
    optimize(&mut p, passes);
    script_ops(&p)
}

/// Every byte the two runs leave, from one random start; `abs_only`
/// leaves out the temporaries, which are dead past the block (so a pass
/// may drop their writes).
fn agree(before: &[Op], after: &[Op], seed: u64, abs_only: bool) -> Result<(), String> {
    let mut r = Rng(seed | 1);
    let mut start = Mem::new();
    for t in [true, false] {
        for i in 0..96u32 {
            let at = if t { i } else { 0xC0A0 + i };
            start.insert((t, at), r.next() as u8);
        }
    }
    let (mut m1, mut m2) = (start.clone(), start);
    if run(before, &mut m1).is_none() || run(after, &mut m2).is_none() {
        return Ok(());
    }
    for (k, v) in &m1 {
        if abs_only && k.0 {
            continue;
        }
        if m2.get(k) != Some(v) {
            return Err(format!(
                "byte {k:?}: {v} as written, {:?} folded",
                m2.get(k)
            ));
        }
    }
    Ok(())
}

fn differential(passes: &Passes, abs_only: bool, trials: u64) {
    let types = [U8, I8, U16, I16, Px, U32, I32];
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut checked, mut changed, mut modeled) = (0, 0, 0);
    for trial in 0..trials {
        let ty = types[r.below(types.len() as u64) as usize];
        let other = types[r.below(types.len() as u64) as usize];
        let ops = random_block(&mut r, ty, other);
        let got = passed(&ops, passes);
        for s in 0..4 {
            if let Err(e) = agree(&ops, &got, trial * 7 + s, abs_only) {
                panic!("trial {trial} ({ty:?}): {e}\nwritten: {ops:#?}\nfolded: {got:#?}");
            }
        }
        if got != ops {
            changed += 1;
        }
        let mut m = Mem::new();
        if run(&got, &mut m).is_some() {
            modeled += 1;
        }
        checked += 1;
    }
    assert_eq!(checked, trials);
    // Not vacuous: the pass rewrote many blocks, and the model ran them.
    assert!(changed * 4 > trials, "{changed} of {trials} rewritten");
    assert!(modeled * 10 > trials * 9, "{modeled} of {trials} modeled");
}

/// Fold alone: every byte, temporaries included, ends as written.
#[test]
fn rv158_random_chains_fold_to_the_same_bytes() {
    differential(&Passes::only(&[Pass::Fold]), false, 1200);
}

/// Every pass: every absolute byte ends as written.
#[test]
fn rv158_random_chains_under_every_pass_leave_the_same_memory() {
    differential(&Passes::all(), true, 400);
}

/// A signed type's most negative constant subtracted, then a sum: the
/// combined constant is the wrapped one, for every `x`.
#[test]
fn rv158_the_most_negative_constant_subtracted_chains_exactly() {
    for ty in [I8, I16, Px, I32] {
        let t = tmp(0, ty);
        let ops = vec![
            Op::Bin {
                op: Arith::Sub,
                dst: t.clone(),
                a: t.clone(),
                b: imm(ty.lo(), ty),
            },
            Op::Bin {
                op: Arith::Sub,
                dst: abs(0xC0B0, ty),
                a: t.clone(),
                b: imm(ty.lo(), ty),
            },
        ];
        let got = passed(&ops, &Passes::only(&[Pass::Fold]));
        assert_ne!(got, ops, "{ty:?}: the chain is reassociated");
        for s in 0..64 {
            agree(&ops, &got, s, false).unwrap_or_else(|e| panic!("{ty:?}: {e}"));
        }
    }
}

/// A chain as long as a block gets: one op per step, all folded into one
/// sum within the loop's bound.
#[test]
fn rv158_a_long_in_place_chain_folds_to_one_sum() {
    for ty in [U8, U16, Px] {
        let t = tmp(0, ty);
        let ops: Vec<Op> = (0..40)
            .map(|i| Op::Bin {
                op: if i % 3 == 0 { Arith::Sub } else { Arith::Add },
                dst: t.clone(),
                a: t.clone(),
                b: imm(i * 37 % 200, ty),
            })
            .chain([Op::Bin {
                op: Arith::Add,
                dst: abs(0xC0B0, ty),
                a: t.clone(),
                b: imm(5, ty),
            }])
            .collect();
        let got = passed(&ops, &Passes::only(&[Pass::Fold]));
        assert!(got.len() <= 2, "{ty:?}: {} ops left", got.len());
        for s in 0..16 {
            agree(&ops, &got, s, false).unwrap_or_else(|e| panic!("{ty:?}: {e}"));
        }
    }
}
