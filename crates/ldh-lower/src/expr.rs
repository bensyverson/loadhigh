//! Expressions and places to operands, and conditions to branches
//! (patterns.md §3–§5: loads, stores, arithmetic and comparisons).

use ldh_ir::ast::{self, BinaryOp, ExprKind, Name, Origin, PlaceBase, UnaryOp};
use ldh_ir::lir::{Arith, BlockId, Compare, Cond, Op, Operand, ScriptOwner, Term};
use ldh_tables::{BinOp, SatOp, Scalar};

use crate::LowerError;
use crate::code::{Lower, TEMPS};

fn scalar(t: &ast::Type) -> Option<Scalar> {
    match t {
        ast::Type::Scalar(s) => Some(*s),
        ast::Type::Enum(_) => Some(Scalar::U8),
        _ => None,
    }
}

impl Lower<'_> {
    /// A fresh temporary of type `t`.
    pub fn temp(&mut self, t: &ast::Type, o: &Origin) -> Result<Operand, LowerError> {
        let ty = scalar(t).ok_or_else(|| self.unsupported("a value of this type", o))?;
        self.temp_of(ty, o)
    }

    /// A temporary's index is its first byte, so a wide one takes as many
    /// indexes as it has bytes.
    fn temp_of(&mut self, ty: Scalar, o: &Origin) -> Result<Operand, LowerError> {
        let index = self.next_temp;
        let bytes = ty.bytes() as u8;
        if u16::from(index) + u16::from(bytes) > u16::from(TEMPS) {
            return Err(
                self.unsupported("an expression needing more than 8 bytes of temporaries", o)
            );
        }
        self.next_temp += bytes;
        Ok(Operand::Tmp { index, ty })
    }

    /// The owner's own field `f`, or a scene field of the current scene.
    fn owner_field(&self, f: ast::FieldIx, o: &Origin) -> Result<Operand, LowerError> {
        let (offset, ty) = match self.owner {
            ScriptOwner::Kind(k) => match self.statics.kind_field(k, f)? {
                (offset, Some(ty)) => (offset, ty),
                (_, None) => return Err(self.unsupported("a whole `pos`", o)),
            },
            ScriptOwner::Scene(s) => self.statics.scene_fields[s][f.index()],
        };
        Ok(if self.item.is_some() {
            Operand::Saved { offset, ty }
        } else {
            Operand::Base { offset, ty }
        })
    }

    fn name(&mut self, n: &Name, o: &Origin) -> Result<Operand, LowerError> {
        match n {
            Name::Global(g) => match self.statics.vars.get(&g.0) {
                Some(&(address, ty)) => Ok(Operand::Abs { address, ty }),
                None => Err(self.unsupported("a top-level `let`", o)),
            },
            Name::OwnerField(f) => self.owner_field(*f, o),
            Name::SceneField(s, f) => {
                let s = self.m.scene_ix(*s);
                if self.owner == ScriptOwner::Scene(s) {
                    return self.owner_field(*f, o);
                }
                // A scene's record is at the union's start in every arm.
                let (offset, ty) = self.statics.scene_fields[s][f.index()];
                Ok(Operand::Abs {
                    address: self.statics.union_start + offset,
                    ty,
                })
            }
            Name::Local(slot) => {
                if let Some(t) = self.locals.get(&slot.0) {
                    return Ok(t.clone());
                }
                let why = if self.dead.contains(&slot.0) {
                    "a local live across a wait (frames are not built)"
                } else if self.binders.contains(&slot.0) {
                    "a use of an `on hit` binder"
                } else {
                    "this use of a local"
                };
                Err(self.unsupported(why, o))
            }
            _ => Err(self.unsupported("this name", o)),
        }
    }

    /// `base.field` where `base` is the `for` item or `self`.
    fn field(
        &mut self,
        base: &ast::Expr,
        f: ast::FieldIx,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        match &base.kind {
            ExprKind::Name(Name::Local(slot)) if self.item.is_some_and(|(s, _)| s == slot.0) => {
                let kind = self.item.map(|(_, k)| k).unwrap_or_default();
                match self.statics.kind_field(kind, f)? {
                    (offset, Some(ty)) => Ok(Operand::Base { offset, ty }),
                    _ => Err(self.unsupported("a whole `pos`", o)),
                }
            }
            ExprKind::Name(Name::SelfActor) => self.owner_field(f, o),
            _ => Err(self.unsupported("a field of another actor", o)),
        }
    }

    pub fn place(&mut self, p: &ast::Place) -> Result<Operand, LowerError> {
        if !p.segs.is_empty() {
            return Err(self.unsupported("a place with fields or indexes", &p.origin));
        }
        match &p.base {
            PlaceBase::Name(n) => self.name(n, &p.origin),
            PlaceBase::ActorField { actor, field } => self.field(actor, *field, &p.origin),
        }
    }

    /// An operand holding `e`'s value, computing it into a temporary when
    /// it is not a slot or a constant.
    pub fn expr(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Const(v) => Ok(Operand::Imm {
                value: v.raw(),
                ty: v.ty(),
            }),
            ExprKind::Name(n) => self.name(n, o),
            ExprKind::Field { base, field } => self.field(base, *field, o),
            _ => {
                let t = self.temp(&e.ty, o)?;
                self.expr_into(e, t.clone())?;
                Ok(t)
            }
        }
    }

    /// Computes `e` into `dst`.
    pub fn expr_into(&mut self, e: &ast::Expr, dst: Operand) -> Result<(), LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Binary { op, lhs, rhs, .. } if arith(*op).is_some() => {
                let a = self.expr(lhs)?;
                let b = self.expr(rhs)?;
                let op = arith(*op).unwrap_or(Arith::Add);
                self.op(o, Op::Bin { op, dst, a, b });
            }
            ExprKind::Binary { .. } | ExprKind::Button { .. } | ExprKind::Unary { .. }
                if matches!(e.ty, ast::Type::Scalar(Scalar::Bool)) =>
            {
                let cond = self.cond(e)?;
                self.op(o, Op::Set { dst, cond });
            }
            ExprKind::Convert { value, .. } => {
                let src = self.expr(value)?;
                if src.ty() == dst.ty() {
                    self.op(o, Op::Copy { dst, src });
                } else {
                    self.op(o, Op::Cast { dst, src });
                }
            }
            ExprKind::Const(_) | ExprKind::Name(_) | ExprKind::Field { .. } => {
                let src = self.expr(e)?;
                self.op(o, Op::Copy { dst, src });
            }
            _ => return Err(self.unsupported("this expression", o)),
        }
        Ok(())
    }

    /// A condition the next terminator consumes. `and`, `or` and `not` go
    /// through [`Lower::branch`].
    fn cond(&mut self, e: &ast::Expr) -> Result<Cond, LowerError> {
        Ok(match &e.kind {
            ExprKind::Binary {
                op: BinaryOp::Arith(op),
                lhs,
                rhs,
                ..
            } if op.compares() => {
                let a = self.expr(lhs)?;
                let b = self.expr(rhs)?;
                let (a, b) = self.one_type(a, b, &e.origin)?;
                Cond::Compare {
                    op: compare(*op),
                    a,
                    b,
                }
            }
            ExprKind::Button { set, button } => Cond::Button {
                set: *set,
                button: *button,
            },
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => Cond::Not(Box::new(self.cond(operand)?)),
            _ => Cond::Truthy(self.expr(e)?),
        })
    }

    /// A comparison's operands in one type, so LIR's `Compare` never meets
    /// two (06 ▸ LIR): integers of two types compare by value (04 §6), the
    /// one pair the checker leaves unconverted, so each widens to the
    /// narrowest type holding both ranges. A constant is retyped, any other
    /// operand cast into a temporary. A pair no type holds (`u32` with a
    /// signed integer) is refused by name.
    fn one_type(
        &mut self,
        a: Operand,
        b: Operand,
        o: &Origin,
    ) -> Result<(Operand, Operand), LowerError> {
        let (x, y) = (a.ty(), b.ty());
        if x == y {
            return Ok((a, b));
        }
        let Some(ty) = holding(x, y) else {
            let what = format!("a meeting of {} and {}", x.name(), y.name());
            return Err(self.unsupported(&what, o));
        };
        let a = self.widen(a, ty, o)?;
        let b = self.widen(b, ty, o)?;
        Ok((a, b))
    }

    fn widen(&mut self, v: Operand, ty: Scalar, o: &Origin) -> Result<Operand, LowerError> {
        Ok(match v {
            _ if v.ty() == ty => v,
            Operand::Imm { value, .. } => Operand::Imm { value, ty },
            src => {
                let dst = self.temp_of(ty, o)?;
                self.op(
                    o,
                    Op::Cast {
                        dst: dst.clone(),
                        src,
                    },
                );
                dst
            }
        })
    }

    /// Ends the current block in a branch on `e` to `t` or `f`.
    pub fn branch(&mut self, e: &ast::Expr, t: BlockId, f: BlockId) -> Result<(), LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                lhs,
                rhs,
                ..
            } => {
                let mid = self.new_block(o);
                if *op == BinaryOp::And {
                    self.branch(lhs, mid, f)?;
                } else {
                    self.branch(lhs, t, mid)?;
                }
                self.enter(mid);
                self.branch(rhs, t, f)
            }
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => self.branch(operand, f, t),
            ExprKind::Const(v) => {
                self.finish(o, Term::Goto(if v.raw() != 0 { t } else { f }));
                Ok(())
            }
            ExprKind::Binary {
                op: BinaryOp::Arith(op),
                lhs,
                rhs,
                ..
            } if op.compares()
                && matches!(
                    (scalar(&lhs.ty), scalar(&rhs.ty)),
                    (Some(Scalar::U8), Some(Scalar::I8)) | (Some(Scalar::I8), Some(Scalar::U8))
                ) =>
            {
                self.byte_compare(compare(*op), lhs, rhs, t, f, o)
            }
            _ => {
                let cond = self.cond(e)?;
                self.finish(
                    o,
                    Term::If {
                        cond,
                        then: t,
                        otherwise: f,
                    },
                );
                Ok(())
            }
        }
    }
}

impl Lower<'_> {
    /// A branch on a `u8` against an `i8`, by value (04 §6) and in one
    /// byte: a negative `i8` is below every `u8`, which decides it; else
    /// both are `u8`s. One-byte rows only (C5, then C1–C7), where widening
    /// both to `i16` would need a `Cast` and a two-byte compare the pattern
    /// table has no row for (review rv114 F3).
    fn byte_compare(
        &mut self,
        op: Compare,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        t: BlockId,
        f: BlockId,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let a = self.expr(lhs)?;
        let b = self.expr(rhs)?;
        let signed_right = b.ty() == Scalar::I8;
        let signed = if signed_right { b.clone() } else { a.clone() };
        // With the signed side negative, the unsigned side is the greater.
        let negative_holds = match op {
            Compare::Ne => true,
            Compare::Gt | Compare::Ge => signed_right,
            Compare::Lt | Compare::Le => !signed_right,
            Compare::Eq => false,
        };
        let unsigned = self.new_block(o);
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Lt,
                    a: signed,
                    b: Operand::Imm {
                        value: 0,
                        ty: Scalar::I8,
                    },
                },
                then: if negative_holds { t } else { f },
                otherwise: unsigned,
            },
        );
        self.enter(unsigned);
        let cond = Cond::Compare {
            op,
            a: retyped(a, Scalar::U8),
            b: retyped(b, Scalar::U8),
        };
        self.finish(
            o,
            Term::If {
                cond,
                then: t,
                otherwise: f,
            },
        );
        Ok(())
    }
}

/// `o` read as type `ty`, of the same width: the same bytes.
fn retyped(o: Operand, ty: Scalar) -> Operand {
    match o {
        Operand::Imm { value, .. } => Operand::Imm {
            value: value & 0xFF,
            ty,
        },
        Operand::Base { offset, .. } => Operand::Base { offset, ty },
        Operand::Saved { offset, .. } => Operand::Saved { offset, ty },
        Operand::Abs { address, .. } => Operand::Abs { address, ty },
        Operand::Tmp { index, .. } => Operand::Tmp { index, ty },
    }
}

/// The narrowest type holding every value of the integer types `x` and
/// `y`: the first of 04 §6's order whose range covers both.
fn holding(x: Scalar, y: Scalar) -> Option<Scalar> {
    use Scalar::*;
    if !(x.integer() && y.integer()) {
        return None;
    }
    let (lo, hi) = (x.lo().min(y.lo()), x.hi().max(y.hi()));
    [U8, I8, U16, I16, U32, I32]
        .into_iter()
        .find(|t| t.lo() <= lo && hi <= t.hi())
}

fn arith(op: BinaryOp) -> Option<Arith> {
    Some(match op {
        BinaryOp::Arith(b) => match b {
            BinOp::Add => Arith::Add,
            BinOp::Sub => Arith::Sub,
            BinOp::Mul => Arith::Mul,
            BinOp::Div => Arith::Div,
            BinOp::Rem => Arith::Rem,
            BinOp::BitAnd => Arith::And,
            BinOp::BitOr => Arith::Or,
            BinOp::BitXor => Arith::Xor,
            _ => return None,
        },
        BinaryOp::Wrap(w) => match w {
            ast::WrapOp::Add => Arith::Add,
            ast::WrapOp::Sub => Arith::Sub,
            ast::WrapOp::Mul => Arith::Mul,
        },
        BinaryOp::Sat(SatOp::Add) => Arith::SatAdd,
        BinaryOp::Sat(SatOp::Sub) => Arith::SatSub,
        _ => return None,
    })
}

fn compare(op: BinOp) -> Compare {
    match op {
        BinOp::Lt => Compare::Lt,
        BinOp::Le => Compare::Le,
        BinOp::Gt => Compare::Gt,
        BinOp::Ge => Compare::Ge,
        BinOp::Eq => Compare::Eq,
        _ => Compare::Ne,
    }
}
