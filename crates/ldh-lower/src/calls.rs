//! K1 and K2 (patterns.md §7): a call of a `proc` or `fn` stores its
//! arguments into the callee's static frame (frames.rs), each scalar
//! copied and each `inout`, actor or record argument as its address, then
//! `call`s the callee's routine; a value comes back in the frame's `ret`
//! slot. And the callee's side: its parameters, locals and `return`.

use ldh_ir::ast::{self, Arg, Callee, Name, Origin};
use ldh_ir::lir::{Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::frames::{Frame, Param};
use crate::statics::Slot;

/// A frame slot's leaves at their addresses.
pub(crate) fn abs_leaves(slot: &Slot) -> Vec<Operand> {
    slot.leaves
        .iter()
        .map(|l| Operand::Abs {
            address: slot.offset + l.rel,
            ty: l.ty,
        })
        .collect()
}

/// A pointed-at value's leaves through the pointer at `ptr` (`rarg`).
fn ind_leaves(ptr: u16, leaves: &[crate::composite::Leaf]) -> Vec<Operand> {
    leaves
        .iter()
        .map(|l| Operand::Ind {
            ptr,
            offset: l.rel,
            ty: l.ty,
        })
        .collect()
}

/// What a call stores before it calls.
enum Store {
    Copy(Vec<Operand>, Vec<Operand>),
    Addr(u16, Operand),
    Data(u16, Vec<u8>),
}

impl Lower<'_> {
    fn frame_of(&self, id: usize, o: &Origin) -> Result<Frame, LowerError> {
        self.statics.frames[id]
            .clone()
            .map_err(|why| self.unsupported(&why, o))
    }

    /// The routine's own frame, in a routine.
    fn own_frame(&self, o: &Origin) -> Result<Frame, LowerError> {
        let id = self
            .routine
            .ok_or_else(|| self.unsupported("a parameter outside a proc or fn", o))?;
        self.frame_of(id, o)
    }

    /// K1: a call of a `proc` or `fn` through its frame; its `ret` slot.
    pub(crate) fn call(&mut self, o: &Origin, c: &ast::Call) -> Result<Option<Slot>, LowerError> {
        let (Callee::Fn(id) | Callee::Proc(id)) = c.callee else {
            return Err(self.unsupported("this call", o));
        };
        let id = id.index();
        let frame = self.frame_of(id, o)?;
        if frame.params.len() != c.args.len() {
            return Err(LowerError::Internal(format!(
                "a call with {} arguments of {} parameters",
                c.args.len(),
                frame.params.len()
            )));
        }
        // Every argument is evaluated, and any call in it made, before the
        // first store into this frame.
        let mut stores = Vec::new();
        for (param, arg) in frame.params.iter().zip(&c.args) {
            stores.push(match (param, arg) {
                (Param::Value(slot), Arg::Value(e)) => {
                    Store::Copy(abs_leaves(slot), self.parts(e)?)
                }
                (
                    Param::Ptr {
                        at, kind: Some(_), ..
                    },
                    Arg::Value(e),
                ) => Store::Addr(*at, self.actor_address(e)?),
                (Param::Ptr { at, .. }, Arg::Value(e)) => {
                    let parts = self.parts(e)?;
                    if parts.iter().all(|p| matches!(p, Operand::Imm { .. })) {
                        let mut bytes = Vec::new();
                        for p in &parts {
                            let Operand::Imm { value, ty } = p else {
                                unreachable!()
                            };
                            for i in 0..ty.bytes() {
                                bytes.push(((value >> (8 * i)) & 0xFF) as u8);
                            }
                        }
                        Store::Data(*at, bytes)
                    } else {
                        Store::Addr(*at, self.addressable(parts, &e.origin)?)
                    }
                }
                (Param::Ptr { at, .. }, Arg::Inout(p)) => {
                    let parts = self.place_parts(p)?;
                    Store::Addr(*at, self.addressable(parts, &p.origin)?)
                }
                (Param::Value(_), Arg::Inout(p)) => {
                    return Err(LowerError::Internal(format!(
                        "an `&` argument to a value parameter at {}",
                        self.m.at(&p.origin)
                    )));
                }
            });
        }
        for s in stores {
            match s {
                Store::Copy(dst, src) => {
                    for (d, s) in dst.into_iter().zip(src) {
                        self.op(o, Op::Copy { dst: d, src: s });
                    }
                }
                Store::Addr(dst, of) => self.op(o, Op::Addr { dst, of }),
                Store::Data(dst, bytes) => self.op(o, Op::AddrData { dst, bytes }),
            }
        }
        self.op(
            o,
            Op::Call {
                routine: id,
                live_temps: self.next_temp,
            },
        );
        if !self.called.contains(&id) {
            self.called.push(id);
        }
        Ok(frame.ret)
    }

    /// A value's first leaf, whose address K2 passes: one held in memory
    /// (a temporary dies at the callee's first expression).
    fn addressable(&self, parts: Vec<Operand>, o: &Origin) -> Result<Operand, LowerError> {
        match parts.into_iter().next() {
            Some(Operand::Tmp { .. }) | Some(Operand::Imm { .. }) | None => Err(self.unsupported(
                "a record or vector held in temporaries passed by address",
                o,
            )),
            Some(p) => Ok(p),
        }
    }

    /// The address of the actor `e` names, as an operand at its slot's
    /// first byte.
    fn actor_address(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        self.actor_field_at(e, 0, ldh_tables::Scalar::U8)
    }

    /// A `fn` call's value, a leaf at a time, copied from the callee's
    /// `ret` slot.
    pub(crate) fn call_parts(
        &mut self,
        o: &Origin,
        c: &ast::Call,
    ) -> Result<Vec<Operand>, LowerError> {
        let ret = self
            .call(o, c)?
            .ok_or_else(|| self.unsupported("the value of a call with none", o))?;
        Ok(abs_leaves(&ret))
    }

    /// A parameter's leaves in a routine: a copied scalar's frame slot, or
    /// a pointed-at value's through its `rarg`.
    pub(crate) fn param_parts(
        &self,
        i: ast::ParamIx,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let frame = self.own_frame(o)?;
        match &frame.params[i.index()] {
            Param::Value(slot) => Ok(abs_leaves(slot)),
            Param::Ptr {
                at,
                leaves,
                kind: None,
            } => Ok(ind_leaves(*at, leaves)),
            Param::Ptr { kind: Some(_), .. } => {
                Err(self.unsupported("an actor parameter as a value", o))
            }
        }
    }

    /// An actor parameter's pointer and kind, in a routine.
    pub(crate) fn actor_param(
        &self,
        i: ast::ParamIx,
        o: &Origin,
    ) -> Result<(u16, usize), LowerError> {
        match &self.own_frame(o)?.params[i.index()] {
            Param::Ptr {
                at, kind: Some(k), ..
            } => Ok((*at, *k)),
            _ => Err(self.unsupported("this parameter as an actor", o)),
        }
    }

    /// A local's leaves in a routine's frame.
    pub(crate) fn frame_local(
        &self,
        slot: ast::LocalSlot,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let frame = self.own_frame(o)?;
        frame
            .locals
            .get(slot.0 as usize)
            .cloned()
            .flatten()
            .map(|s| abs_leaves(&s))
            .ok_or_else(|| self.unsupported("a local of this type in a proc or fn", o))
    }

    /// `let x = value` in a routine: into the local's frame slot.
    pub(crate) fn let_in_frame(
        &mut self,
        o: &Origin,
        slot: ast::LocalSlot,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let dst = self.frame_local(slot, o)?;
        self.copy_into(o, dst, value)
    }

    /// `dst = value`, a leaf at a time; a scalar computed straight into
    /// its slot.
    fn copy_into(
        &mut self,
        o: &Origin,
        dst: Vec<Operand>,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        if let [d] = dst.as_slice()
            && !crate::composite::is_composite(&value.ty)
        {
            return self.expr_into(value, d.clone());
        }
        let src = self.parts(value)?;
        for (d, s) in dst.into_iter().zip(src) {
            if d != s {
                self.op(o, Op::Copy { dst: d, src: s });
            }
        }
        Ok(())
    }

    /// `return` in a routine (T5, its value into the frame's `ret` slot).
    pub(crate) fn return_stmt(
        &mut self,
        o: &Origin,
        value: Option<&ast::Expr>,
    ) -> Result<(), LowerError> {
        if self.routine.is_none() {
            return Err(self.unsupported("`return` outside a proc or fn", o));
        }
        if let Some(v) = value {
            let ret = self.own_frame(o)?.ret.ok_or_else(|| {
                LowerError::Internal("a value returned from a proc with none".into())
            })?;
            self.copy_into(o, abs_leaves(&ret), v)?;
        }
        self.finish(o, Term::Return);
        Ok(())
    }

    /// Whether a name is a routine's parameter or frame local.
    pub(crate) fn in_frame(&self, n: &Name) -> bool {
        self.routine.is_some() && matches!(n, Name::Param(_) | Name::Local(_))
    }
}
