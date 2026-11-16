//! The value forms Pong brings beyond the order programs (leaf rFk4FV):
//! `if` expressions, negation, `abs`, `sign`, `min`, `max` and `rand`
//! (patterns.md U1, U3, U4, K12, by branches and copies where a row is a
//! branch), `K.alive` (K6), fields of a single kind (K7), of an `on hit`
//! binder (`ref.f`, Errata 12) and of a reference to a single kind, and
//! enum members.

use ldh_ir::ast::{self, Arg, Builtin, Callee, ExprKind, Name, Origin};
use ldh_ir::lir::{Arith, BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// Where an actor's fields are, for a field access.
enum ActorAt {
    /// The current base: the owner, or the `for` item.
    Base,
    /// The owner through F1's saved base.
    Saved,
    /// A single kind's one slot (K7).
    Single(usize),
    /// The `on hit` binder's slot (`ref.f`).
    Other,
    /// An actor parameter's slot, through the pointer at this frame
    /// address (`rarg`, K2).
    Ind(u16),
}

/// Why an `on hit` binder read after a wait is refused.
pub(crate) const BINDER_AFTER_WAIT: &str = "an `on hit` binder read after a wait (phase 4 keeps the other slot only while it enters the handler)";

fn imm(value: i64, ty: Scalar) -> Operand {
    Operand::Imm { value, ty }
}

impl Lower<'_> {
    /// The forms of a value [`Lower::expr_into`] hands on: computes `e`
    /// into `dst`, or refuses it by name.
    pub(crate) fn value_into(&mut self, e: &ast::Expr, dst: Operand) -> Result<(), LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Member(m) => {
                let src = imm(m.index() as i64, dst.ty());
                self.op(o, Op::Copy { dst, src });
            }
            // Constants as `expr` makes them.
            ExprKind::TileKind { .. } | ExprKind::Frame { .. } | ExprKind::Anim { .. } => {
                let src = self.expr(e)?;
                self.op(o, Op::Copy { dst, src });
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let (t, f, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
                self.branch(cond, t, f)?;
                let keep = self.next_temp;
                for (b, arm) in [(t, then), (f, otherwise)] {
                    self.enter(b);
                    self.expr_into(arm, dst.clone())?;
                    self.next_temp = keep;
                    self.finish(o, Term::Goto(join));
                }
                self.enter(join);
            }
            ExprKind::Unary {
                op: ast::UnaryOp::Neg,
                operand,
            } => {
                let src = self.expr(operand)?;
                self.negate(o, dst, src);
            }
            ExprKind::Alive(_) => {
                let (t, f, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
                self.branch(e, t, f)?;
                for (b, v) in [(t, 1), (f, 0)] {
                    self.enter(b);
                    let src = imm(v, dst.ty());
                    self.op(
                        o,
                        Op::Copy {
                            dst: dst.clone(),
                            src,
                        },
                    );
                    self.finish(o, Term::Goto(join));
                }
                self.enter(join);
            }
            ExprKind::Call(c) => self.builtin_into(c, dst, o)?,
            _ => return Err(self.unsupported("this expression", o)),
        }
        Ok(())
    }

    /// U1: `dst = 0 - src`.
    fn negate(&mut self, o: &Origin, dst: Operand, src: Operand) {
        let zero = imm(0, src.ty());
        self.op(
            o,
            Op::Bin {
                op: Arith::Sub,
                dst,
                a: zero,
                b: src,
            },
        );
    }

    fn builtin_into(&mut self, c: &ast::Call, dst: Operand, o: &Origin) -> Result<(), LowerError> {
        if c.callee == Callee::Builtin(Builtin::TileAt) {
            return self.tile_at_into(c, dst, o);
        }
        let Callee::Builtin(b) = c.callee else {
            let mut parts = self.call_ret(o, c)?;
            if parts.len() != 1 {
                return Err(self.unsupported("a whole record or vector here", o));
            }
            self.op(
                o,
                Op::Copy {
                    dst,
                    src: parts.remove(0),
                },
            );
            return Ok(());
        };
        let mut vals = Vec::new();
        for a in &c.args {
            match a {
                Arg::Value(v) => vals.push(v),
                Arg::Inout(_) => return Err(self.unsupported("an `&` argument", o)),
            }
        }
        match (b, vals.as_slice()) {
            (Builtin::Abs, [v]) => {
                let v = self.expr(v)?;
                let (neg, pos, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
                self.below_zero(o, &v, neg, pos);
                self.enter(neg);
                self.negate(o, dst.clone(), v.clone());
                self.finish(o, Term::Goto(join));
                self.enter(pos);
                self.op(o, Op::Copy { dst, src: v });
                self.finish(o, Term::Goto(join));
                self.enter(join);
            }
            (Builtin::Sign, [v]) => {
                let v = self.expr(v)?;
                let ty = dst.ty();
                let (neg, rest, zero, pos, join) = (
                    self.new_block(o),
                    self.new_block(o),
                    self.new_block(o),
                    self.new_block(o),
                    self.new_block(o),
                );
                self.below_zero(o, &v, neg, rest);
                self.enter(rest);
                let cond = Cond::Compare {
                    op: Compare::Eq,
                    a: v.clone(),
                    b: imm(0, v.ty()),
                };
                self.finish(
                    o,
                    Term::If {
                        cond,
                        then: zero,
                        otherwise: pos,
                    },
                );
                for (b, s) in [(neg, -1), (zero, 0), (pos, 1)] {
                    self.enter(b);
                    let src = imm(s, ty);
                    self.op(
                        o,
                        Op::Copy {
                            dst: dst.clone(),
                            src,
                        },
                    );
                    self.finish(o, Term::Goto(join));
                }
                self.enter(join);
            }
            // floor clears the fraction, ceil adds one ulp short of a whole
            // first, wrapping (ldh-tables convert.rs): W1/W7 and B1's `and`
            // per byte (patterns.md Errata 18; S7's X15–X17).
            (Builtin::Floor | Builtin::Ceil, [v]) => {
                let v = self.expr(v)?;
                let ty = dst.ty();
                if !ty.fixed() {
                    self.op(o, Op::Copy { dst, src: v });
                    return Ok(());
                }
                let below = (1i64 << ty.frac()) - 1;
                let mut src = v;
                if b == Builtin::Ceil {
                    self.op(
                        o,
                        Op::Bin {
                            op: Arith::Add,
                            dst: dst.clone(),
                            a: src,
                            b: imm(below, ty),
                        },
                    );
                    src = dst.clone();
                }
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::And,
                        dst,
                        a: src,
                        b: imm(!below, ty),
                    },
                );
            }
            (Builtin::Min | Builtin::Max, [x, y]) => {
                let x = self.expr(x)?;
                let y = self.expr(y)?;
                // min: y when y < x, else x; max: y when x < y, else x.
                let (a, b) = if b == Builtin::Min {
                    (y.clone(), x.clone())
                } else {
                    (x.clone(), y.clone())
                };
                let (take_y, take_x, join) =
                    (self.new_block(o), self.new_block(o), self.new_block(o));
                let cond = Cond::Compare {
                    op: Compare::Lt,
                    a,
                    b,
                };
                self.finish(
                    o,
                    Term::If {
                        cond,
                        then: take_y,
                        otherwise: take_x,
                    },
                );
                for (blk, src) in [(take_y, y), (take_x, x)] {
                    self.enter(blk);
                    self.op(
                        o,
                        Op::Copy {
                            dst: dst.clone(),
                            src,
                        },
                    );
                    self.finish(o, Term::Goto(join));
                }
                self.enter(join);
            }
            (Builtin::Rand(None), [lo, hi]) => {
                let bound = |e: &ast::Expr| match e.kind {
                    ExprKind::Const(v) if (0..=255).contains(&v.raw()) => Some(v.raw() as u8),
                    _ => None,
                };
                let (Some(lo), Some(hi)) = (bound(lo), bound(hi)) else {
                    return Err(self.unsupported("a `rand` with computed bounds", o));
                };
                if dst.ty().bytes() != 1 || hi < lo {
                    return Err(self.unsupported("a `rand` wider than a byte", o));
                }
                self.op(o, Op::Rand { dst, lo, hi });
            }
            (Builtin::Rand(Some(_)), _) => {
                return Err(self.unsupported("a `rand` of a named stream", o));
            }
            _ => return Err(self.unsupported("this built-in", o)),
        }
        Ok(())
    }

    /// Ends the block in a branch to `t` when `v < 0`, else `f`.
    fn below_zero(&mut self, o: &Origin, v: &Operand, t: BlockId, f: BlockId) {
        let cond = Cond::Compare {
            op: Compare::Lt,
            a: v.clone(),
            b: imm(0, v.ty()),
        };
        self.finish(
            o,
            Term::If {
                cond,
                then: t,
                otherwise: f,
            },
        );
    }

    /// K6: ends the block in a branch on whether single kind `k`'s slot
    /// passes F1's slot test (its byte 1 to 63: live, not kill-pending).
    pub(crate) fn alive_branch(
        &mut self,
        base: &ast::Expr,
        t: BlockId,
        f: BlockId,
    ) -> Result<(), LowerError> {
        let o = &base.origin;
        let ExprKind::Name(Name::Single(k)) = base.kind else {
            return Err(self.unsupported("`alive` of a reference", o));
        };
        let group = self.single(self.m.kind_ix(k), o)?;
        let byte = Operand::Single {
            group,
            offset: 0,
            ty: Scalar::U8,
        };
        let mid = self.new_block(o);
        let test = |op, n| Cond::Compare {
            op,
            a: byte.clone(),
            b: imm(n, Scalar::U8),
        };
        self.finish(
            o,
            Term::If {
                cond: test(Compare::Lt, 1),
                then: f,
                otherwise: mid,
            },
        );
        self.enter(mid);
        self.finish(
            o,
            Term::If {
                cond: test(Compare::Le, 63),
                then: t,
                otherwise: f,
            },
        );
        Ok(())
    }

    fn single(&self, kind: usize, o: &Origin) -> Result<usize, LowerError> {
        self.statics
            .single_group(kind)
            .ok_or_else(|| self.unsupported("a field of a kind with no single slot", o))
    }

    /// Where the actor `base` names keeps its fields, and its kind (None:
    /// the owner's own).
    fn actor_at(&self, base: &ast::Expr) -> Result<(ActorAt, Option<usize>), LowerError> {
        let o = &base.origin;
        Ok(match &base.kind {
            ExprKind::Name(Name::Local(slot)) if self.item.is_some_and(|(s, _)| s == slot.0) => {
                (ActorAt::Base, self.item.map(|(_, k)| k))
            }
            ExprKind::Name(Name::SelfActor) => {
                let at = if self.item.is_some() {
                    ActorAt::Saved
                } else {
                    ActorAt::Base
                };
                (at, None)
            }
            ExprKind::Name(Name::Single(k)) => {
                let k = self.m.kind_ix(*k);
                (ActorAt::Single(self.single(k, o)?), Some(k))
            }
            ExprKind::Name(Name::Local(slot)) if self.binders.contains(&slot.0) => {
                let k = self
                    .hit_kind
                    .ok_or_else(|| self.unsupported("a binder of this trigger", o))?;
                (ActorAt::Other, Some(k))
            }
            ExprKind::Name(Name::Local(slot)) if self.single_refs.contains_key(&slot.0) => {
                let k = self.single_refs[&slot.0];
                (ActorAt::Single(self.single(k, o)?), Some(k))
            }
            ExprKind::Name(Name::Local(slot)) if self.dead_binders.contains(&slot.0) => {
                return Err(self.unsupported(BINDER_AFTER_WAIT, o));
            }
            ExprKind::Name(Name::Param(i)) => {
                let (ptr, k) = self.actor_param(*i, o)?;
                (ActorAt::Ind(ptr), Some(k))
            }
            _ => return Err(self.unsupported("a field of another actor", o)),
        })
    }

    /// `base.f` as the operands of its leaves: one for a scalar.
    pub(crate) fn actor_field(
        &mut self,
        base: &ast::Expr,
        f: ast::FieldIx,
    ) -> Result<Vec<Operand>, LowerError> {
        let (at, kind) = self.actor_at(base)?;
        let slot = match kind {
            Some(k) => self.statics.kind_slot(k, f)?,
            None => match self.owner {
                ldh_ir::lir::ScriptOwner::Kind(k) => self.statics.kind_slot(k, f)?,
                ldh_ir::lir::ScriptOwner::Scene(_) => {
                    return Err(self.unsupported("`self` in a scene", &base.origin));
                }
            },
        };
        let parts: Vec<(u16, Scalar)> = slot
            .leaves
            .iter()
            .map(|l| (slot.offset + l.rel, l.ty))
            .collect();
        Ok(parts
            .into_iter()
            .map(|(offset, ty)| match at {
                ActorAt::Base => Operand::Base { offset, ty },
                ActorAt::Saved => Operand::Saved { offset, ty },
                ActorAt::Single(group) => Operand::Single { group, offset, ty },
                ActorAt::Other => Operand::Other { offset, ty },
                ActorAt::Ind(ptr) => Operand::Ind { ptr, offset, ty },
            })
            .collect())
    }

    /// The byte at `offset` of the actor `base` names, as an operand.
    pub(crate) fn actor_field_at(
        &mut self,
        base: &ast::Expr,
        offset: u16,
        ty: Scalar,
    ) -> Result<Operand, LowerError> {
        let (at, _) = self.actor_at(base)?;
        Ok(match at {
            ActorAt::Base => Operand::Base { offset, ty },
            ActorAt::Saved => Operand::Saved { offset, ty },
            ActorAt::Single(group) => Operand::Single { group, offset, ty },
            ActorAt::Other => Operand::Other { offset, ty },
            ActorAt::Ind(ptr) => Operand::Ind { ptr, offset, ty },
        })
    }
}

/// Every operand of a block, for a rewrite.
pub(crate) fn operands_mut(b: &mut ldh_ir::lir::Block, f: &mut dyn FnMut(&mut Operand)) {
    fn cond(c: &mut Cond, f: &mut dyn FnMut(&mut Operand)) {
        match c {
            Cond::Truthy(o) => f(o),
            Cond::Compare { a, b, .. } => {
                f(a);
                f(b);
            }
            Cond::Button { .. } => {}
            Cond::Not(c) => cond(c, f),
        }
    }
    for op in &mut b.ops {
        match op {
            Op::Copy { dst, src } | Op::Cast { dst, src } => {
                f(dst);
                f(src);
            }
            Op::Bin { dst, a, b, .. } => {
                f(dst);
                f(a);
                f(b);
            }
            Op::Set { dst, cond: c } => {
                f(dst);
                cond(c, f);
            }
            Op::Spawn { args, ok, .. } => {
                for (_, o) in args {
                    f(o);
                }
                if let Some(o) = ok {
                    f(o);
                }
            }
            Op::Rand { dst, .. } | Op::Shift { dst, .. } => f(dst),
            Op::Addr { of, .. } => f(of),
            Op::SetTile {
                map, cx, cy, tile, ..
            } => {
                f(map);
                f(cx);
                f(cy);
                f(tile);
            }
            Op::PropsAt { dst, map, cx, cy } | Op::TileAt { dst, map, cx, cy } => {
                f(dst);
                f(map);
                f(cx);
                f(cy);
            }
            _ => {}
        }
    }
    if let Term::If { cond: c, .. } = &mut b.term {
        cond(c, f);
    }
}
