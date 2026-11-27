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
//! One exception (06 Revision 610): a chain of constant adds and
//! subtracts is reassociated where the wrapped result is provably the
//! same ([`chain`]), even past an intermediate overflow.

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
    // Each step shortens the block or moves an in-place sum one op on, so
    // this bound is never reached; it guards the loop all the same.
    for _ in 0..2 * b.ops.len() {
        if !chain(&mut b.ops) {
            break;
        }
        changed = true;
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

/// One reassociation of a constant chain in `ops` (06 Revision 610): two
/// adjacent ops `t = x ± k1` then `d = t ± k2`, every operand of one
/// non-`bool` type, as `d = x + (±k1 ± k2)` wrapped to it. Wrapping
/// addition is associative, so the result is the two ops' wrapped result
/// for every `x`; where the first would overflow, the interpreter stops
/// before anything reads it. A saturating op, a cast, or anything else
/// between them ends the chain. Where `x` is `t` itself, `t`'s own sum is
/// kept after the combined one (or dropped, both being `t`), so `t` ends
/// as before; elsewhere the first op stays for any later read of `t`, and
/// the forward pass removes it where none reads it.
fn chain(ops: &mut Vec<Op>) -> bool {
    for i in 1..ops.len() {
        let (Some((d1, x, k1)), Some((d2, a2, k2))) = (sum(&ops[i - 1]), sum(&ops[i])) else {
            continue;
        };
        let ty = d1.ty();
        if a2 != d1 || d2.ty() != ty || x.ty() != ty || ty == Scalar::Bool {
            continue;
        }
        let k = Operand::Imm {
            value: ty.wrap(i128::from(k1) + i128::from(k2)),
            ty,
        };
        let one = Op::Bin {
            op: Arith::Add,
            dst: d2.clone(),
            a: x.clone(),
            b: k,
        };
        if x == d1 {
            if d2 == d1 {
                // t = t ± k1; t = t ± k2: one sum.
                if !matches!(d1, Operand::Tmp { .. } | Operand::Abs { .. }) {
                    continue;
                }
                ops.splice(i - 1..=i, [one]);
            } else if apart(&d2, &d1) {
                // t = t ± k1; d = t ± k2: d from t's old value first.
                let first = ops[i - 1].clone();
                ops.splice(i - 1..=i, [one, first]);
            } else {
                continue;
            }
        } else if apart(&d1, &x) {
            ops[i] = one;
        } else {
            continue;
        }
        return true;
    }
    false
}

/// `op` as (destination, source, signed constant) when it is `dst = a +
/// k` or `dst = a - k`, the constant an immediate of the op's type.
fn sum(op: &Op) -> Option<(Operand, Operand, i64)> {
    let Op::Bin { op, dst, a, b } = op else {
        return None;
    };
    let Operand::Imm { value, ty } = b else {
        return None;
    };
    if *ty != dst.ty() {
        return None;
    }
    let k = match op {
        Arith::Add => *value,
        Arith::Sub => -*value,
        _ => return None,
    };
    Some((dst.clone(), a.clone(), k))
}

/// Whether two operands provably share no byte: places of fixed bytes
/// apart, or an immediate. A place through a base or a pointer may share
/// one with anything.
fn apart(a: &Operand, b: &Operand) -> bool {
    let fixed = |o: &Operand| matches!(o, Operand::Tmp { .. } | Operand::Abs { .. });
    matches!(a, Operand::Imm { .. })
        || matches!(b, Operand::Imm { .. })
        || (fixed(a) && fixed(b) && !ops::overlap(a, b))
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

/// The arm [`run`] takes at `b`'s test, when it does: `b` folded as it is
/// in a program `known` describes. What the effect check holds a
/// narrowed branch to.
pub(crate) fn takes(b: &Block, known: &Known, private: &Private) -> Option<bool> {
    let Term::If { then, .. } = &b.term else {
        return None;
    };
    let mut folded = b.clone();
    block(&mut folded, known, private);
    match folded.term {
        Term::Goto(t) => Some(t == *then),
        _ => None,
    }
}
