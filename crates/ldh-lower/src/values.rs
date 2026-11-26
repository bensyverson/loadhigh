//! The value forms Pong brings beyond the order programs (leaf rFk4FV):
//! `if` expressions, negation, `abs`, `sign`, `min`, `max` and `rand`
//! (patterns.md U1, U3, U4, K12, by branches and copies where a row is a
//! branch), `K.alive` (K6), fields of a single kind (K7), of an `on hit`
//! binder (`ref.f`, Errata 12) and of a reference to a single kind, and
//! enum members, and `~` (patterns.md Errata 131).

use ldh_ir::ast::{self, Arg, Builtin, Callee, ExprKind, Name, Origin};
use ldh_ir::lir::{Arith, ArrayAt, BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::frames::ActorTy;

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
    /// A script-held reference local's actor, by its slot: its address
    /// copied into `wRefAt` at the access (script_refs.rs).
    Held(u32),
}

/// Why an `on hit` binder read after a wait is refused.
pub(crate) const BINDER_AFTER_WAIT: &str = "an `on hit` binder read after a wait (phase 4 keeps the other slot only while it enters the handler)";

pub(crate) fn imm(value: i64, ty: Scalar) -> Operand {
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
            ExprKind::TileKind { .. }
            | ExprKind::Frame { .. }
            | ExprKind::Anim { .. }
            | ExprKind::Row(..) => {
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
            // `~x` is `x ^` every bit of its integer type (04 ▸ 6, bitwise).
            ExprKind::Unary {
                op: ast::UnaryOp::BitNot,
                operand,
            } if !dst.ty().fixed() && dst.ty() != Scalar::Bool => {
                let ty = dst.ty();
                let ones = if ty.signed() {
                    -1
                } else {
                    (1i64 << ty.bits()) - 1
                };
                let a = self.expr(operand)?;
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Xor,
                        dst,
                        a,
                        b: imm(ones, ty),
                    },
                );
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
            ExprKind::Index { base, index } => self.index_into(base, index, dst, o)?,
            ExprKind::Spawn(spawn) => self.spawn_value(o, spawn, dst)?,
            ExprKind::Coalesce { value, default } => self.coalesce_into(value, default, dst, o)?,
            ExprKind::Await(_) => {
                let [src] = <[Operand; 1]>::try_from(self.awaited_leaves(e)?).map_err(|_| {
                    LowerError::Internal("an awaited scalar of several leaves".into())
                })?;
                self.op(o, Op::Copy { dst, src });
            }
            _ => {
                let what = format!("{} as a value", crate::naming::expr_kind(&e.kind));
                return Err(self.unsupported(&what, o));
            }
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
        if let Callee::Builtin(Builtin::Canvas(op)) = c.callee
            && !op.draws()
        {
            return self.canvas_read_into(o, op, c, dst);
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
            (Builtin::Min | Builtin::Max, [_, _, ..]) => self.min_max_into(b, &vals, dst, o)?,
            // One read of the `SIN` table at the byte angle, which `cos`
            // turns a quarter turn on, wrapping as a `u8` does.
            (Builtin::Sin | Builtin::Cos, [angle]) => {
                let mut index = self.expr(angle)?;
                if b == Builtin::Cos {
                    let t = self.temp_of(Scalar::U8, o)?;
                    self.op(
                        o,
                        Op::Bin {
                            op: Arith::Add,
                            dst: t.clone(),
                            a: index,
                            b: imm(64, Scalar::U8),
                        },
                    );
                    index = t;
                }
                let at = ArrayAt::Rom(crate::arrays::SIN_TABLE);
                self.op(
                    o,
                    Op::LoadAt {
                        dst,
                        array: at,
                        index,
                    },
                );
            }
            (Builtin::AngleOf, [v]) => self.angle_of_into(v, dst, o)?,
            (Builtin::Rand(stream), [lo, hi]) => {
                if dst.ty().bytes() != 1 {
                    return Err(self.unsupported("a `rand` wider than a byte", o));
                }
                let bound = |e: &ast::Expr| match e.kind {
                    ExprKind::Const(v) if (0..=255).contains(&v.raw()) => Some(v.raw() as u8),
                    _ => None,
                };
                let stream = match stream {
                    None => None,
                    Some(s) => Some(self.rng_word(s, o)?),
                };
                let op = match (bound(lo), bound(hi)) {
                    (Some(lo), Some(hi)) if lo <= hi => Op::Rand {
                        dst,
                        lo,
                        hi,
                        stream,
                    },
                    // Bounds read at run time, or constants a one-byte
                    // count cannot take (signed, reversed), loaded before
                    // the step as the interpreter evaluates the arguments
                    // before it advances the stream.
                    _ => {
                        let (lo, hi) = (self.expr(lo)?, self.expr(hi)?);
                        if lo.ty().bytes() != 1 || hi.ty().bytes() != 1 {
                            return Err(self.unsupported("a `rand` wider than a byte", o));
                        }
                        Op::RandSpan {
                            dst,
                            lo,
                            hi,
                            stream,
                        }
                    }
                };
                self.op(o, op);
            }
            (Builtin::Count | Builtin::First, [pool]) => {
                self.pool_count_first(b == Builtin::First, pool, dst, o)?;
            }
            (Builtin::Any | Builtin::All, [set, pred]) => {
                self.any_all(b == Builtin::Any, set, pred, dst, o)?;
            }
            (Builtin::Restore | Builtin::HasSave, _) => self.save_read(c, dst, o)?,
            _ => {
                let what = format!("the built-in `{}` as a value", b.word());
                return Err(self.unsupported(&what, o));
            }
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

    pub(crate) fn single(&self, kind: usize, o: &Origin) -> Result<usize, LowerError> {
        self.statics
            .single_group(kind)
            .ok_or_else(|| self.unsupported("a field of a kind with no single slot", o))
    }

    /// Where the actor `base` names keeps its fields, and its type (None:
    /// the owner's own).
    fn actor_at(&mut self, base: &ast::Expr) -> Result<(ActorAt, Option<ActorTy>), LowerError> {
        let o = &base.origin;
        let item = |s: &Self| s.item.map(|(_, k)| ActorTy::Kind(k));
        Ok(match &base.kind {
            ExprKind::Name(Name::Local(slot)) if self.item.is_some_and(|(s, _)| s == slot.0) => {
                (ActorAt::Base, item(self))
            }
            ExprKind::Name(Name::Builtin(ast::BuiltinValue::It)) if self.item.is_some() => {
                (ActorAt::Base, item(self))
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
                (ActorAt::Single(self.single(k, o)?), Some(ActorTy::Kind(k)))
            }
            ExprKind::Name(Name::Local(slot)) if self.binders.contains(&slot.0) => {
                let k = self
                    .hit_kind
                    .ok_or_else(|| self.unsupported("a binder of this trigger", o))?;
                (ActorAt::Other, Some(ActorTy::Kind(k)))
            }
            ExprKind::Name(Name::Local(slot)) if self.single_refs.contains_key(&slot.0) => {
                let k = self.single_refs[&slot.0];
                (ActorAt::Single(self.single(k, o)?), Some(ActorTy::Kind(k)))
            }
            ExprKind::Name(Name::Local(slot)) if self.dead_binders.contains(&slot.0) => {
                return Err(self.unsupported(BINDER_AFTER_WAIT, o));
            }
            ExprKind::Name(Name::Local(slot)) if self.framed() => {
                let (ptr, a) = self.actor_local(*slot, &base.ty, o)?;
                (ActorAt::Ind(ptr), Some(a))
            }
            ExprKind::Name(Name::Param(i)) => {
                let (ptr, a) = self.actor_param(*i, &base.ty, o)?;
                (ActorAt::Ind(ptr), Some(a))
            }
            ExprKind::Name(Name::Local(slot)) if self.script_ref(slot.0).is_some() => {
                let a = crate::calls::ref_ty(self.m, &base.ty)
                    .ok_or_else(|| self.unsupported("this local as an actor", o))?;
                (ActorAt::Held(slot.0), Some(a))
            }
            _ => return Err(self.unsupported("a field of another actor", o)),
        })
    }

    /// `base.f` as the operands of its leaves, one for a scalar; through
    /// a script-held reference, copied out at once (script_refs.rs).
    pub(crate) fn actor_field(
        &mut self,
        base: &ast::Expr,
        f: ast::FieldIx,
    ) -> Result<Vec<Operand>, LowerError> {
        let parts = self.actor_field_raw(base, f)?;
        self.copied_out(parts, &base.origin)
    }

    /// `base.f` as the operands of its leaves, a script-held reference's
    /// `Ind` through `wRefAt` valid only until the next access.
    pub(crate) fn actor_field_raw(
        &mut self,
        base: &ast::Expr,
        f: ast::FieldIx,
    ) -> Result<Vec<Operand>, LowerError> {
        let (at, who) = self.actor_at(base)?;
        let at = match at {
            ActorAt::Held(slot) => ActorAt::Ind(self.script_ref_ptr(slot, &base.origin)?),
            at => at,
        };
        let slot = self.field_slot(&base.ty, who, f, &base.origin)?;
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
                ActorAt::Held(_) => unreachable!("resolved above"),
            })
            .collect())
    }

    /// The byte at `offset` of the actor `base` names, as an operand; a
    /// script-held reference's `Ind` through `wRefAt`, valid only until
    /// the next access.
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
            ActorAt::Held(slot) => Operand::Ind {
                ptr: self.script_ref_ptr(slot, &base.origin)?,
                offset,
                ty,
            },
        })
    }
}
