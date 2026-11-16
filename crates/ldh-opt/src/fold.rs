//! 06's pass 5, constant folding and propagation: an op whose operands are
//! all known is replaced by a copy of its result, and a test whose
//! operands are known by the branch it takes. Known is a constant, a
//! temporary or private frame byte the block has just set to one, or,
//! with specialization, a value the whole program agrees on
//! ([`Known`]); forwarding then carries each result to its reads.
//!
//! It folds by the run-time rules exactly (04 §6, ldh-tables): a sum,
//! difference, product or quotient only when the interpreter's checked
//! operator gives a value (an overflow or a division by zero, which stop
//! the interpreter, stay in place, 06 Revision 22), a cast only when the
//! interpreter's checked `as` holds, a bitwise op on the raw bytes as the
//! ROM does it, a saturating op clamped, a shift as ldh-tables shifts.

use ldh_ir::lir::{Arith, Block, Compare, Cond, Op, Operand, Program, Term};
use ldh_tables::{BinOp, SatOp, Scalar, Value, one_type};

use crate::known::Known;
use crate::ops::{self, Effect, Private};

pub(crate) fn run(p: &mut Program, global: bool) -> bool {
    let private = Private::of(p);
    let known = if global {
        Known::of(p, &private)
    } else {
        Known::default()
    };
    let mut changed = false;
    for s in &mut p.scripts {
        changed |= unit(&mut s.blocks, &known, &private);
    }
    for r in &mut p.routines {
        changed |= unit(&mut r.blocks, &known, &private);
    }
    changed
}

fn unit(blocks: &mut [Block], known: &Known, private: &Private) -> bool {
    let mut changed = false;
    for b in blocks {
        changed |= block(b, known, private);
    }
    changed
}

/// What the block's code so far has set each place to.
struct Facts<'k> {
    known: &'k Known,
    set: Vec<(Operand, i64)>,
}

impl Facts<'_> {
    fn value(&self, o: &Operand) -> Option<Value> {
        let raw = match o {
            Operand::Imm { value, .. } => Some(*value),
            _ => self
                .set
                .iter()
                .find(|(p, _)| p == o)
                .map(|(_, v)| *v)
                .or_else(|| self.known.value(o)),
        }?;
        Some(Value::new(raw, o.ty()))
    }

    fn written(&mut self, w: &Operand) {
        self.set.retain(|(p, _)| !ops::overlap(p, w));
    }
}

fn block(b: &mut Block, known: &Known, private: &Private) -> bool {
    let mut facts = Facts {
        known,
        set: Vec::new(),
    };
    let mut changed = false;
    for op in &mut b.ops {
        if let Some(folded) = fold(op, &facts) {
            *op = folded;
            changed = true;
        }
        match ops::effect(op) {
            Effect::Barrier => facts.set.clear(),
            Effect::State | Effect::None => {}
        }
        for w in ops::writes(op) {
            facts.written(&w);
        }
        if let Op::Copy {
            dst,
            src: Operand::Imm { value, .. },
        } = op
            && ops::tracked(dst, private).is_some()
        {
            facts.set.push((dst.clone(), *value));
        }
    }
    if let Term::If {
        cond,
        then,
        otherwise,
    } = &b.term
        && let Some(holds) = test(cond, &facts)
    {
        b.term = Term::Goto(if holds { *then } else { *otherwise });
        changed = true;
    }
    changed
}

/// `op` as a copy of its result, when its operands are known.
fn fold(op: &Op, f: &Facts) -> Option<Op> {
    let (dst, v) = match op {
        Op::Cast { dst, src } => {
            let v = ldh_tables::checked_as(f.value(src)?, dst.ty()).ok()?;
            (dst, v)
        }
        Op::Bin { op, dst, a, b } => (dst, arith(*op, f.value(a)?, f.value(b)?)?),
        Op::Shift { dst, left, n } => {
            let v = f.value(dst)?;
            let r = if *left {
                ldh_tables::shl(v, u32::from(*n))
            } else {
                ldh_tables::shr(v, u32::from(*n))
            };
            (dst, r)
        }
        Op::Set { dst, cond } => (dst, Value::new(i64::from(test(cond, f)?), dst.ty())),
        _ => return None,
    };
    if v.ty() != dst.ty() {
        return None;
    }
    Some(Op::Copy {
        dst: dst.clone(),
        src: Operand::Imm {
            value: v.raw(),
            ty: dst.ty(),
        },
    })
}

/// `a op b` by the interpreter's rules, or None where it would stop.
fn arith(op: Arith, a: Value, b: Value) -> Option<Value> {
    let t = a.ty();
    if b.ty() != t {
        return None;
    }
    let bits = |f: fn(i64, i64) -> i64| Some(Value::new(t.wrap(f(a.raw(), b.raw()).into()), t));
    match op {
        Arith::Add => one_type::binop(BinOp::Add, a, b).ok(),
        Arith::Sub => one_type::binop(BinOp::Sub, a, b).ok(),
        Arith::Mul => one_type::binop(BinOp::Mul, a, b).ok(),
        Arith::Div => one_type::binop(BinOp::Div, a, b).ok(),
        Arith::Rem => one_type::binop(BinOp::Rem, a, b).ok(),
        Arith::And => bits(|x, y| x & y),
        Arith::Or => bits(|x, y| x | y),
        Arith::Xor => bits(|x, y| x ^ y),
        Arith::SatAdd => one_type::saturating(SatOp::Add, a, b).ok(),
        Arith::SatSub => one_type::saturating(SatOp::Sub, a, b).ok(),
    }
    .filter(|v| v.ty() == t)
}

/// Whether `c` holds, when its operands are known.
fn test(c: &Cond, f: &Facts) -> Option<bool> {
    match c {
        Cond::Truthy(o) => Some(f.value(o)?.raw() != 0),
        Cond::Compare { op, a, b } => {
            let (a, b) = (f.value(a)?, f.value(b)?);
            if a.ty() != b.ty()
                || a.ty() == Scalar::Bool && !matches!(op, Compare::Eq | Compare::Ne)
            {
                return None;
            }
            let (x, y) = (a.raw(), b.raw());
            Some(match op {
                Compare::Lt => x < y,
                Compare::Le => x <= y,
                Compare::Gt => x > y,
                Compare::Ge => x >= y,
                Compare::Eq => x == y,
                Compare::Ne => x != y,
            })
        }
        Cond::Button { .. } => None,
        Cond::Not(c) => test(c, f).map(|h| !h),
    }
}
