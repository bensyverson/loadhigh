//! Expressions and places to operands, and conditions to branches
//! (patterns.md §3–§5: loads, stores, arithmetic and comparisons).

use ldh_ir::ast::{self, BinaryOp, ExprKind, Name, Origin, UnaryOp};
use ldh_ir::lir::{Arith, BlockId, Compare, Cond, Op, Operand, ScriptOwner, Term};
use ldh_tables::{BinOp, SatOp, Scalar};

use crate::LowerError;
use crate::code::{Lower, TEMPS};
use crate::compare::mixed;
use crate::equality::composite_equality;

/// The one operand of a scalar's leaves.
fn one(mut parts: Vec<Operand>) -> Option<Operand> {
    (parts.len() == 1).then(|| parts.remove(0))
}

pub(crate) fn scalar(t: &ast::Type) -> Option<Scalar> {
    match t {
        ast::Type::Scalar(s) => Some(*s),
        ast::Type::Enum(_)
        | ast::Type::Dir
        | ast::Type::Tile(_)
        | ast::Type::Frame(_)
        | ast::Type::Anim(_)
        | ast::Type::Map(_)
        | ast::Type::Asset(ast::AssetKind::Map) => Some(Scalar::U8),
        // A pool is its slot group's index (pool_params.rs), a `sfx` its
        // sound's number (sfx_handles.rs), a `picture` its index among the
        // program's pictures (blits.rs).
        ast::Type::Pool(_) | ast::Type::ProtocolPool(_) => Some(Scalar::U8),
        ast::Type::Asset(ast::AssetKind::Sfx | ast::AssetKind::Picture) => Some(Scalar::U8),

        // A row is its index, a typed index its integer, each one or two
        // bytes by its table's or array's length (03 ▸ Tables; the
        // interpreter's trace shows both as numbers).
        ast::Type::Index(_, w) | ast::Type::Row(_, w) => Some(w.scalar()),
        // A reference is its slot's address, `none` 0 (composite.rs).
        ast::Type::Kind(_) | ast::Type::Protocol(_) => Some(Scalar::U16),
        ast::Type::Optional(inner)
            if matches!(**inner, ast::Type::Kind(_) | ast::Type::Protocol(_)) =>
        {
            Some(Scalar::U16)
        }
        _ => None,
    }
}

impl Lower<'_> {
    /// A fresh temporary of type `t`.
    pub fn temp(&mut self, t: &ast::Type, o: &Origin) -> Result<Operand, LowerError> {
        let ty = scalar(t).ok_or_else(|| {
            let what = format!("{} held in a temporary", crate::naming::shape(t));
            self.unsupported(&what, o)
        })?;
        self.temp_of(ty, o)
    }

    /// A temporary's index is its first byte, so a wide one takes as many
    /// indexes as it has bytes.
    /// Past the HRAM bytes, a temporary is numbered on into its script's
    /// or routine's spill area (spills.rs), never split across the two.
    pub(crate) fn temp_of(&mut self, ty: Scalar, o: &Origin) -> Result<Operand, LowerError> {
        let bytes = ty.bytes() as u8;
        let mut index = self.next_temp;
        if index < TEMPS && index + bytes > TEMPS {
            index = TEMPS;
        }
        if u16::from(index) + u16::from(bytes) > u16::from(u8::MAX) {
            return Err(self.unsupported(
                "an expression needing more than 255 bytes of temporaries",
                o,
            ));
        }
        self.next_temp = index + bytes;
        Ok(Operand::Tmp { index, ty })
    }

    /// The owner's own scalar field `f`, or a scene field of the current
    /// scene.
    fn owner_field(&self, f: ast::FieldIx, o: &Origin) -> Result<Operand, LowerError> {
        let slot = match self.owner {
            ScriptOwner::Kind(k) => self.statics.kind_slot(k, f)?,
            ScriptOwner::Scene(s) => &self.statics.scene_fields[s][f.index()],
        };
        let ty = slot
            .scalar()
            .ok_or_else(|| self.unsupported("a whole record or vector here", o))?;
        let offset = slot.offset;
        Ok(if self.item.is_some() {
            Operand::Saved { offset, ty }
        } else {
            Operand::Base { offset, ty }
        })
    }

    pub(crate) fn name_operand(&mut self, n: &Name, o: &Origin) -> Result<Operand, LowerError> {
        match n {
            Name::Global(g) => match self.statics.vars.get(&g.0) {
                Some(slot) => match slot.scalar() {
                    Some(ty) => Ok(Operand::Abs {
                        address: slot.offset,
                        ty,
                    }),
                    None if crate::composite::array_of(&self.m.p.globals[g.index()].ty)
                        .is_some() =>
                    {
                        Err(self.unsupported("a whole array here", o))
                    }
                    None => Err(self.unsupported("a whole record or vector here", o)),
                },
                // A top-level `let` of a number is its folded value.
                None => {
                    let d = &self.m.p.globals[g.index()];
                    d.value
                        .as_ref()
                        .and_then(|v| crate::fold::fold(self.m.p, v))
                        .map(|v| Operand::Imm {
                            value: v.raw(),
                            ty: v.ty(),
                        })
                        .ok_or_else(|| self.unsupported("a top-level `let` it cannot fold", o))
                }
            },
            Name::OwnerField(_) if self.routine.is_some() => {
                Err(self.unsupported("an owner's field in a proc or fn", o))
            }
            Name::OwnerField(f) => self.owner_field(*f, o),
            Name::Param(i) => one(self.param_parts(*i, o)?)
                .ok_or_else(|| self.unsupported("a whole record or vector here", o)),
            Name::Local(slot) if slot.0 == crate::any_arrays::COUNTER => self
                .counter
                .clone()
                .ok_or_else(|| LowerError::Internal("an array walk's counter outside it".into())),
            Name::Local(_) if self.is_item(n) => {
                Err(self.unsupported("a `for` item as a value other than into a frame's place", o))
            }
            Name::SelfActor => Err(self.unsupported(
                "`self` as a value other than a call's argument or into a frame's place",
                o,
            )),
            // `let o = spawn K else` names K's one slot and writes no
            // frame slot, so a read of it would be of a slot nothing wrote.
            Name::Local(slot) if self.single_refs.contains_key(&slot.0) => Err(self.unsupported(
                "a `let o = spawn K else` local as a value other than a call's argument or an actor's field (it names its kind's one slot)",
                o,
            )),
            Name::Local(slot) if self.framed() => one(self.frame_local(*slot, o)?)
                .ok_or_else(|| self.unsupported("a whole record or vector here", o)),
            Name::SceneField(s, f) => {
                let s = self.m.scene_ix(*s);
                if self.owner == ScriptOwner::Scene(s) && self.routine.is_none() {
                    return self.owner_field(*f, o);
                }
                // A scene's record is at the union's start in every arm.
                let slot = &self.statics.scene_fields[s][f.index()];
                let ty = slot
                    .scalar()
                    .ok_or_else(|| self.unsupported("a whole record or vector here", o))?;
                Ok(Operand::Abs {
                    address: self.statics.union_start + slot.offset,
                    ty,
                })
            }
            Name::Local(slot) => {
                if let Some(t) = self.locals.get(&slot.0) {
                    return Ok(t.clone());
                }
                let why = if self.dead.contains(&slot.0) {
                    "a local live across a wait that its owner's storage does not keep (trail_frames.rs)"
                } else if self.dead_binders.contains(&slot.0) {
                    crate::values::BINDER_AFTER_WAIT
                } else if self.binders.contains(&slot.0) {
                    "a use of an `on hit` binder"
                } else {
                    "this use of a local"
                };
                Err(self.unsupported(why, o))
            }
            Name::Pool(pid) => self.pool_value(*pid, o),
            Name::Asset(a) if self.m.p.assets[a.index()].kind == ast::AssetKind::Sfx => {
                self.sfx_value(*a, o)
            }
            Name::Asset(a) if self.m.p.assets[a.index()].kind == ast::AssetKind::Song => {
                self.song_value(*a, o)
            }
            // A picture's handle is its index among the program's pictures
            // (blits.rs), as a map's is its handle.
            Name::Asset(a) if self.m.p.assets[a.index()].kind == ast::AssetKind::Picture => {
                crate::blits::picture_index(self.m.p, *a)
                    .map(|picture| Operand::Imm {
                        value: picture as i64,
                        ty: Scalar::U8,
                    })
                    .ok_or_else(|| self.unsupported("a picture as a value other than a `blit`", o))
            }
            // A canvas's handle is its index among the program's canvases
            // (canvases.rs).
            Name::Asset(a) if self.m.p.assets[a.index()].kind == ast::AssetKind::Canvas => {
                crate::canvases::index(self.m.p, *a)
                    .map(|i| Operand::Imm {
                        value: i as i64,
                        ty: Scalar::U8,
                    })
                    .ok_or_else(|| self.unsupported("a canvas of no size", o))
            }
            Name::Asset(a) => match crate::maps::handle(self.m.p, *a) {
                Some(h) => Ok(Operand::Imm {
                    value: h as i64,
                    ty: Scalar::U8,
                }),
                None => Err(self.unsupported("an asset as a value other than a map", o)),
            },
            Name::Builtin(ast::BuiltinValue::Map) => self.scene_map_value(None, o),
            Name::Builtin(ast::BuiltinValue::Loading) => Ok(crate::seamless::loading(self.statics)),
            Name::Builtin(ast::BuiltinValue::Ticks) => self.ticks_operand(),
            Name::Builtin(ast::BuiltinValue::Line) => match &self.band_line {
                Some(line) => Ok(line.clone()),
                None => Err(self.unsupported("`line` outside a raster band", o)),
            },

            Name::Part { sprite, part } => Ok(self.part_byte(*sprite, *part)),
            Name::Pending(sprite) => self.part_pending(*sprite, o),
            _ => {
                let what = format!("a use of {}", crate::naming::name_kind(n));
                Err(self.unsupported(&what, o))
            }
        }
    }

    /// `base.field` of one value: of the `for` item, `self`, a single
    /// kind, an `on hit` binder or a reference to a single kind, or of a
    /// record or vector.
    fn field(
        &mut self,
        base: &ast::Expr,
        f: ast::FieldIx,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        if let ExprKind::Name(Name::SelfActor) = base.kind
            && !matches!(self.owner, ScriptOwner::Kind(_))
        {
            return self.owner_field(f, o);
        }
        one(self.field_parts(base, f, o)?)
            .ok_or_else(|| self.unsupported("a whole record or vector here", o))
    }

    pub fn place(&mut self, p: &ast::Place) -> Result<Operand, LowerError> {
        one(self.place_parts(p)?)
            .ok_or_else(|| self.unsupported("a whole record or vector here", &p.origin))
    }

    /// An operand holding `e`'s value, computing it into a temporary when
    /// it is not a slot or a constant.
    pub(crate) fn expr_unpinned(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::Const(v) => Ok(Operand::Imm {
                value: v.raw(),
                ty: v.ty(),
            }),
            ExprKind::Name(n) => self.name_operand(n, o),
            ExprKind::SceneMap(s) => self.scene_map_value(Some(self.m.scene_ix(*s)), o),
            ExprKind::Field { base, field } => self.field(base, *field, o),
            ExprKind::Member(m) => Ok(Operand::Imm {
                value: m.index() as i64,
                ty: Scalar::U8,
            }),
            // A row by name is its index (03 ▸ Tables).
            ExprKind::Row(_, r) => Ok(Operand::Imm {
                value: i64::from(r.0),
                ty: scalar(&e.ty).unwrap_or(Scalar::U8),
            }),
            ExprKind::None if scalar(&e.ty) == Some(Scalar::U16) => Ok(Operand::Imm {
                value: 0,
                ty: Scalar::U16,
            }),
            ExprKind::TileKind { kind, .. } | ExprKind::Frame { frame: kind, .. } => {
                Ok(Operand::Imm {
                    value: i64::from(*kind),
                    ty: Scalar::U8,
                })
            }
            ExprKind::Anim { sprite, anim } => crate::anims::code(self.m.p, *sprite, *anim)
                .map(|c| Operand::Imm {
                    value: i64::from(c),
                    ty: Scalar::U8,
                })
                .ok_or_else(|| self.unsupported("this animation", o)),
            _ => {
                let t = self.temp(&e.ty, o)?;
                self.expr_into(e, t.clone())?;
                Ok(t)
            }
        }
    }

    /// Computes `e` into `dst`. The temporaries its operands took are free
    /// again once its value is in `dst`, unless `dst` is one of them: a
    /// stack discipline, so a chain of casts and sums fits patterns.md §1's
    /// eight bytes.
    pub fn expr_into(&mut self, e: &ast::Expr, dst: Operand) -> Result<(), LowerError> {
        let mark = self.next_temp;
        self.expr_into_held(e, dst.clone())?;
        let into_new = matches!(dst, Operand::Tmp { index, .. } if index >= mark);
        if !into_new {
            self.next_temp = mark;
        }
        Ok(())
    }

    fn expr_into_held(&mut self, e: &ast::Expr, dst: Operand) -> Result<(), LowerError> {
        let o = &e.origin;
        match &e.kind {
            // A `for` item (or `it`) as a reference: its slot's address,
            // the base (patterns.md Errata 39); `self`'s, the base or
            // inside a `for` the saved base.
            _ if self.base_ref(e) => {
                let Operand::Abs { address, .. } = dst else {
                    return Err(self.unsupported(
                        "a `for` item or `self` as a value other than into a frame's place",
                        o,
                    ));
                };
                let (slot, _) = self.own_slot(e);
                self.op(
                    o,
                    Op::Addr {
                        dst: address,
                        of: slot,
                    },
                );
            }
            ExprKind::Binary {
                op: op @ (BinaryOp::Shl | BinaryOp::Shr),
                lhs,
                rhs,
                ..
            } => {
                let left = *op == BinaryOp::Shl;
                let Some(n) = crate::fold::fold(self.m.p, rhs)
                    .map(|v| v.raw())
                    .filter(|&n| n >= 0)
                else {
                    return self.computed_shift(o, left, lhs, rhs, dst);
                };
                let n = n.min(i64::from(dst.ty().bits())) as u8;
                self.expr_into(lhs, dst.clone())?;
                self.op(o, Op::Shift { dst, left, n });
            }
            ExprKind::Binary {
                op: BinaryOp::Arith(BinOp::Mul) | BinaryOp::Wrap(ast::WrapOp::Mul),
                lhs,
                rhs,
                ..
            } if dst.ty().fixed() => self.fixed_product(o, lhs, rhs, dst)?,
            ExprKind::Binary { op, lhs, rhs, .. } if arith(*op).is_some() => {
                // ldh-gb's `*`, `/` and `%` of one or two integer bytes are
                // div.asm's and mul.asm's (patterns.md Errata 43, 47, 55);
                // a fixed-point quotient and any of four bytes are
                // math32.asm's (Errata 153, 154).
                // A fresh temporary, which nothing else reads, takes the
                // left side's value itself, saving one temporary's bytes.
                let fresh = matches!(dst, Operand::Tmp { index, ty }
                    if u16::from(index) + ty.bytes() as u16 == u16::from(self.next_temp));
                let leaf = matches!(
                    lhs.kind,
                    ExprKind::Const(_)
                        | ExprKind::Name(_)
                        | ExprKind::Field { .. }
                        | ExprKind::Member(_)
                        | ExprKind::TileKind { .. }
                        | ExprKind::Frame { .. }
                        | ExprKind::Anim { .. }
                );
                let (a, b) = if fresh && !leaf {
                    self.expr_into(lhs, dst.clone())?;
                    (dst.clone(), self.expr(rhs)?)
                } else {
                    self.operands(lhs, rhs)?
                };
                let op = arith(*op).unwrap_or(Arith::Add);
                if self.pow2_division(o, op, &dst, &a, &b) {
                    return Ok(());
                }
                self.op(o, Op::Bin { op, dst, a, b });
            }
            // `&&` and `||` as a value, `==` or `!=` of records, and of
            // references that keep a generation (refs.rs), maybe under
            // `not`: their branches (T3) store 1 or 0, since `cond` has no
            // flags form of them to `Set` from.
            ExprKind::Binary {
                op: BinaryOp::And | BinaryOp::Or,
                ..
            } => self.bool_by_branch(e, dst)?,
            _ if composite_equality(e).is_some() => self.bool_by_branch(e, dst)?,
            _ if self.checked_compare(e) => self.bool_by_branch(e, dst)?,
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } if self.checked_compare(operand) => self.bool_by_branch(e, dst)?,
            ExprKind::Binary { .. }
            | ExprKind::Button { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Is { .. }
                if matches!(e.ty, ast::Type::Scalar(Scalar::Bool)) =>
            {
                let cond = self.cond(e)?;
                self.op(o, Op::Set { dst, cond });
            }
            ExprKind::Convert { value, .. } => {
                // A call's value straight from its `ret` slot, read at once.
                let src = match crate::calls::user_call(value) {
                    Some(c) => match self.call_ret(o, c)?.as_slice() {
                        [one] => one.clone(),
                        _ => return Err(self.unsupported("a whole record or vector here", o)),
                    },
                    None => self.expr(value)?,
                };
                if src.ty() == dst.ty() {
                    self.op(o, Op::Copy { dst, src });
                } else {
                    self.op(o, Op::Cast { dst, src });
                }
            }
            ExprKind::Const(_)
            | ExprKind::Name(_)
            | ExprKind::Field { .. }
            | ExprKind::SceneMap(_)
            | ExprKind::None => {
                let src = self.expr(e)?;
                self.op(o, Op::Copy { dst, src });
            }
            _ => self.value_into(e, dst)?,
        }
        Ok(())
    }

    /// An unsigned integer `/` or `%` by a constant power of two as the
    /// shift or mask that gives the same result, instead of the backend's
    /// software division; whether it did. Signed types truncate toward
    /// zero, which a shift does not, and `fx` and `px` are signed, so
    /// neither is touched.
    fn pow2_division(
        &mut self,
        o: &Origin,
        op: Arith,
        dst: &Operand,
        a: &Operand,
        b: &Operand,
    ) -> bool {
        let ty = dst.ty();
        let Operand::Imm { value, ty: bty } = b else {
            return false;
        };
        let divisor_ok = *value > 0 && value & (value - 1) == 0;
        if !matches!(op, Arith::Div | Arith::Rem)
            || !ty.integer()
            || ty.signed()
            || a.ty() != ty
            || *bty != ty
            || !divisor_ok
        {
            return false;
        }
        if op == Arith::Rem {
            let mask = Operand::Imm {
                value: value - 1,
                ty,
            };
            self.op(
                o,
                Op::Bin {
                    op: Arith::And,
                    dst: dst.clone(),
                    a: a.clone(),
                    b: mask,
                },
            );
            return true;
        }
        if a != dst {
            self.op(
                o,
                Op::Copy {
                    dst: dst.clone(),
                    src: a.clone(),
                },
            );
        }
        let n = value.trailing_zeros() as u8;
        if n > 0 {
            self.op(
                o,
                Op::Shift {
                    dst: dst.clone(),
                    left: false,
                    n,
                },
            );
        }
        true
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
                let (a, b) = self.operands(lhs, rhs)?;
                let (a, b) = self.one_type(a, b, &e.origin)?;
                Cond::Compare {
                    op: compare(*op),
                    a,
                    b,
                }
            }
            ExprKind::Is { value, variant } => self.is_cond(value, *variant)?,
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
            ExprKind::Alive(base) => self.alive_branch(base, t, f),
            _ if composite_equality(e).is_some() => self.composite_branch(e, t, f),
            _ if self.checked_compare(e) => self.ref_branch(e, t, f),
            ExprKind::Binary {
                op: BinaryOp::Arith(op),
                lhs,
                rhs,
                ..
            } if op.compares() && mixed(scalar(&lhs.ty), scalar(&rhs.ty)) => {
                self.mixed_compare(compare(*op), lhs, rhs, t, f, o)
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
