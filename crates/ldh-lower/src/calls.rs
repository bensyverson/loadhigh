//! K1 and K2 (patterns.md §7): a call of a `proc` or `fn` stores its
//! arguments into the callee's static frame (frames.rs), each scalar
//! copied and each `inout`, actor or record argument as its address, then
//! `call`s the callee's routine; a value comes back in the frame's `ret`
//! slot. And the callee's side: its parameters, locals and `return`.

use ldh_ir::ast::{self, Arg, Callee, Name, Origin};
use ldh_ir::lir::{Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{Leaf, NARROW_TEXT};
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
fn ind_leaves(ptr: u16, leaves: &[Leaf]) -> Vec<Operand> {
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
pub(crate) enum Store {
    Copy(Vec<Operand>, Vec<Operand>),
    Addr(u16, Operand),
    Data(u16, Vec<u8>),
}

/// `o` moved `k` bytes on, as type `ty`: the leaf `k` bytes past it in the
/// same place; None for an operand that names no memory.
pub(crate) fn shifted(o: &Operand, k: u16, ty: Scalar) -> Option<Operand> {
    Some(match *o {
        Operand::Abs { address, .. } => Operand::Abs {
            address: address + k,
            ty,
        },
        Operand::Base { offset, .. } => Operand::Base {
            offset: offset + k,
            ty,
        },
        Operand::Saved { offset, .. } => Operand::Saved {
            offset: offset + k,
            ty,
        },
        Operand::Other { offset, .. } => Operand::Other {
            offset: offset + k,
            ty,
        },
        Operand::Ind { ptr, offset, .. } => Operand::Ind {
            ptr,
            offset: offset + k,
            ty,
        },
        Operand::Single { group, offset, .. } => Operand::Single {
            group,
            offset: offset + k,
            ty,
        },
        Operand::Imm { .. } | Operand::Tmp { .. } => return None,
    })
}

/// Whether `parts` are one place's leaves at `leaves`' offsets from the
/// first, so the first's address is the value's (K2). Review rv124 F2: a
/// construction of slots, or of slots out of order, is not.
fn one_place(parts: &[Operand], leaves: &[Leaf]) -> bool {
    let Some(first) = parts.first() else {
        return false;
    };
    parts.len() == leaves.len()
        && parts
            .iter()
            .zip(leaves)
            .all(|(p, l)| shifted(first, l.rel, l.ty).as_ref() == Some(p))
}

impl Lower<'_> {
    /// The leaves of a record argument `e` for a parameter of `leaves`. One
    /// below a computed index stays where it lies, to be passed by its
    /// address, rather than copied out of the array into temporaries (two
    /// copies of the whole record a call: out, then into the frame); if its
    /// leaves are not one place's after all, or the frame copies it
    /// (`copied`), or reads are pinned, they are copied out as before.
    fn argument_parts(
        &mut self,
        e: &ast::Expr,
        leaves: &[Leaf],
        copied: bool,
    ) -> Result<Vec<Operand>, LowerError> {
        if !copied
            && !self.pin_reads
            && matches!(e.ty, ast::Type::Record(_))
            && let Some((root, segs)) = crate::indexed::chain(e)
            && self.computed(&segs)
        {
            let found = self.chain_in_place(root, &segs, &e.origin)?;
            if one_place(&found, leaves) {
                return Ok(found);
            }
            return self.stage(found, &e.origin);
        }
        self.parts(e)
    }
}

/// The actor type a reference of type `t` (or an optional one) names.
pub(crate) fn ref_ty(m: &crate::model::Model<'_>, t: &ast::Type) -> Option<crate::frames::ActorTy> {
    match t {
        ast::Type::Optional(inner) => crate::frames::actor_ty(m, inner),
        t => crate::frames::actor_ty(m, t),
    }
}

/// The user `proc` or `fn` call `e` is, if it is one.
pub(crate) fn user_call(e: &ast::Expr) -> Option<&ast::Call> {
    match &e.kind {
        ast::ExprKind::Call(c) if matches!(c.callee, Callee::Fn(_) | Callee::Proc(_)) => Some(c),
        _ => None,
    }
}

impl Lower<'_> {
    fn frame_of(&self, id: usize, o: &Origin) -> Result<Frame, LowerError> {
        self.statics.frames[id]
            .clone()
            .map_err(|why| self.unsupported(&why, o))
    }

    /// The frame the code being lowered names its parameters and locals
    /// in: the innermost task's being lowered, else the routine's own.
    pub(crate) fn own_frame(&self, o: &Origin) -> Result<Frame, LowerError> {
        if let Some(f) = self.tasks.last() {
            return Ok(f.clone());
        }
        let id = self
            .routine
            .ok_or_else(|| self.unsupported("a parameter outside a proc or fn", o))?;
        self.frame_of(id, o)
    }

    /// Whether the code being lowered keeps its parameters and locals in
    /// a frame: a routine's, or a task's.
    pub(crate) fn framed(&self) -> bool {
        self.routine.is_some() || !self.tasks.is_empty()
    }

    /// K1: a call of a `proc` or `fn` through its frame; its `ret` slot.
    pub(crate) fn call(&mut self, o: &Origin, c: &ast::Call) -> Result<Option<Slot>, LowerError> {
        let (Callee::Fn(id) | Callee::Proc(id)) = c.callee else {
            let what = format!(
                "a call of {} through a frame",
                crate::naming::callee(&c.callee)
            );
            return Err(self.unsupported(&what, o));
        };
        let id = id.index();
        if matches!(c.callee, Callee::Proc(_)) && self.in_place(id) {
            return self.call_placed(o, c, id);
        }
        let frame = self.frame_of(id, o)?;
        self.store_args(&frame, &c.args, o, false)?;
        self.record_map_call(id, &c.args);
        self.op(
            o,
            Op::Call {
                routine: id,
                live_temps: self.next_temp.min(crate::code::TEMPS),
            },
        );
        if !self.called.contains(&id) {
            self.called.push(id);
            self.call_sites.push((self.routine, id, *o));
        }
        // Its arguments' staging values stay live across the call.
        self.stage_calls.push((id, self.literals.stage));
        self.note_tear_call(id);
        Ok(frame.ret)
    }

    /// Each argument into its parameter's place in `frame` (K1, K2): every
    /// argument evaluated, and any call in it made, before the first
    /// store. A record or vector that is one place's leaves is passed by
    /// that place's address, which the checker's exclusivity rule keeps a
    /// callee that cannot wait from writing; `copied` (a task's frame,
    /// read across waits while other trails may write that place) copies
    /// it into the frame's scratch slot instead (review rv131 F1).
    pub(crate) fn store_args(
        &mut self,
        frame: &Frame,
        args: &[Arg],
        o: &Origin,
        copied: bool,
    ) -> Result<(), LowerError> {
        let c = args;
        if frame.params.len() != c.len() {
            return Err(LowerError::Internal(format!(
                "a call with {} arguments of {} parameters",
                c.len(),
                frame.params.len()
            )));
        }
        // Every argument is evaluated, and any call in it made, before the
        // first store into this frame.
        let mut stores = Vec::new();
        let last = c.len().saturating_sub(1);
        for (n, (param, arg)) in frame.params.iter().zip(c).enumerate() {
            let single = match arg {
                Arg::Value(e) => self.single_ref_kind(e),
                Arg::Inout(_) => None,
            };
            let store = match (param, arg) {
                // `self` into a task's frame: its slot's address, two
                // bytes, where the frame keeps a reference as its address
                // (the checked form's two leaves come through `parts`).
                (Param::Value(slot), Arg::Value(e))
                    if self.self_ref(e) && !self.checked_ref(&e.ty) =>
                {
                    match abs_leaves(slot).as_slice() {
                        [Operand::Abs { address, .. }] => Store::Addr(*address, self.own_slot(e).0),
                        _ => return Err(self.unsupported("`self` into this parameter", &e.origin)),
                    }
                }
                // A scene-local `let o = spawn K(..) else { .. }` of a
                // single kind names that kind's one slot (stmts.rs ▸
                // guard), which no `kill` can end, so its reference is the
                // slot's address alone.
                (Param::Value(slot), Arg::Value(e)) if single.is_some() => {
                    let kind = single.unwrap_or_default();
                    match abs_leaves(slot).as_slice() {
                        [Operand::Abs { address, .. }] => Store::Addr(
                            *address,
                            Operand::Single {
                                group: self.single(kind, &e.origin)?,
                                offset: 0,
                                ty: Scalar::U8,
                            },
                        ),
                        _ => {
                            return Err(
                                self.unsupported("a spawned local into this parameter", &e.origin)
                            );
                        }
                    }
                }
                (Param::Value(slot), Arg::Value(e)) => {
                    let dst = abs_leaves(slot);
                    let src = self.parts(e)?;
                    // A wide text's run cannot fit a narrower place: refuse
                    // it rather than cut it to its descriptor. The reach is
                    // the value's leaves, not its type: a record built with
                    // a wide text's value is wider than its record type
                    // (review rv226 F9, rv230 F1).
                    if src.len() > dst.len() {
                        return Err(self.unsupported(NARROW_TEXT, &e.origin));
                    }
                    Store::Copy(dst, src)
                }
                (
                    Param::Ptr {
                        at, actor: Some(_), ..
                    },
                    Arg::Value(e),
                ) => Store::Addr(*at, self.actor_address(e)?),
                (
                    Param::Ptr {
                        at,
                        leaves,
                        scratch,
                        ..
                    },
                    Arg::Value(e),
                ) => {
                    // The last argument's call value is read straight from
                    // its `ret` slot, which no later argument's call can
                    // overwrite before the stores; any other is copied out
                    // first (review rv124 F1).
                    let parts = match user_call(e) {
                        Some(call) if n == last => self.call_ret(&e.origin, call)?,
                        _ if crate::composite::array_of(&e.ty).is_some() => {
                            self.array_arg_parts(e)?
                        }
                        _ => self.argument_parts(e, leaves, copied)?,
                    };
                    let from_call = user_call(e).is_some();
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
                    } else if !copied && !from_call && one_place(&parts, leaves) {
                        self.address_store(*at, parts[0].clone(), &e.origin)?
                    } else {
                        // A computed value, or a `fn`'s, whose `ret` slot
                        // the callee may call that `fn` again over: copied
                        // into the frame's scratch slot and passed by it.
                        let scratch = scratch.as_ref().ok_or_else(|| {
                            self.unsupported("a computed value passed by address", &e.origin)
                        })?;
                        let dst = abs_leaves(scratch);
                        // A value holding a wide text's run cannot fit the
                        // narrower scratch: refuse it rather than cut it
                        // (review rv226 F9, rv230 F1).
                        if parts.len() > dst.len() {
                            return Err(self.unsupported(NARROW_TEXT, &e.origin));
                        }
                        let of = dst[0].clone();
                        stores.push(Store::Copy(dst, parts));
                        Store::Addr(*at, of)
                    }
                }
                (Param::Ptr { at, leaves, .. }, Arg::Inout(p)) => {
                    // A write through the pointer is not followed by the
                    // camera's clamp (camera.rs).
                    if crate::camera::is_camera(p) {
                        return Err(self.unsupported("an `&camera` argument", &p.origin));
                    }
                    let parts = self.place_parts(p)?;
                    if !one_place(&parts, leaves) {
                        return Err(self.unsupported(
                            "an `&` argument whose leaves are not one place's",
                            &p.origin,
                        ));
                    }
                    self.address_store(*at, parts[0].clone(), &p.origin)?
                }
                (Param::Value(_), Arg::Inout(p)) => {
                    return Err(LowerError::Internal(format!(
                        "an `&` argument to a value parameter at {}",
                        self.m.at(&p.origin)
                    )));
                }
            };
            stores.push(store);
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
        Ok(())
    }

    /// The kind (walk index) whose one slot `e` names, when `e` is a local
    /// bound by `let o = spawn K(..) else { .. }` of a single kind, or one
    /// of those made an optional or protocol reference.
    fn single_ref_kind(&self, e: &ast::Expr) -> Option<usize> {
        let mut e = e;
        while let ast::ExprKind::Convert { value, .. } = &e.kind {
            e = value;
        }
        match &e.kind {
            ast::ExprKind::Name(Name::Local(slot)) => self.single_refs.get(&slot.0).copied(),
            _ => None,
        }
    }

    /// The address of the actor `e` names, as an operand at its slot's
    /// first byte.
    fn actor_address(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        self.actor_field_at(e, 0, ldh_tables::Scalar::U8)
    }

    /// A `fn` call's value as the callee's `ret` slot's leaves: valid only
    /// until the next call, so read at once (an assignment's or a `let`'s
    /// copy, a `return`'s).
    pub(crate) fn call_ret(
        &mut self,
        o: &Origin,
        c: &ast::Call,
    ) -> Result<Vec<Operand>, LowerError> {
        let ret = self
            .call(o, c)?
            .ok_or_else(|| self.unsupported("the value of a call with none", o))?;
        Ok(abs_leaves(&ret))
    }

    /// A `fn` call's value, leaves `range` of it, copied from the callee's
    /// `ret` slot into temporaries, so a second call of the same `fn`
    /// (`mk(a).x + mk(3).x`) does not overwrite it (review rv124 F1;
    /// patterns.md Errata 18: copied by the caller).
    pub(crate) fn call_parts_in(
        &mut self,
        o: &Origin,
        c: &ast::Call,
        range: Option<std::ops::Range<usize>>,
    ) -> Result<Vec<Operand>, LowerError> {
        let ret = self.call_ret(o, c)?;
        let range = range.unwrap_or(0..ret.len());
        let ret = ret
            .get(range)
            .ok_or_else(|| self.unsupported("this field of a record or vector", o))?
            .to_vec();
        let mut out = Vec::new();
        for r in ret {
            let t = self.temp(&ast::Type::Scalar(r.ty()), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src: r,
                },
            );
            out.push(t);
        }
        Ok(out)
    }

    /// A `fn` call's whole value, copied out (`call_parts_in`).
    pub(crate) fn call_parts(
        &mut self,
        o: &Origin,
        c: &ast::Call,
    ) -> Result<Vec<Operand>, LowerError> {
        self.call_parts_in(o, c, None)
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
                actor: None,
                ..
            } => Ok(ind_leaves(*at, leaves)),
            // A reference is its slot's address, which the pointer holds.
            Param::Ptr {
                at, actor: Some(_), ..
            } => Ok(vec![Operand::Abs {
                address: *at,
                ty: Scalar::U16,
            }]),
        }
    }

    /// An actor parameter's pointer and type, in a routine or task; or a
    /// reference parameter's place, which holds the address the same way.
    pub(crate) fn actor_param(
        &self,
        i: ast::ParamIx,
        ty: &ast::Type,
        o: &Origin,
    ) -> Result<(u16, crate::frames::ActorTy), LowerError> {
        match &self.own_frame(o)?.params[i.index()] {
            Param::Ptr {
                at, actor: Some(a), ..
            } => Ok((*at, *a)),
            Param::Value(slot) => {
                let a = ref_ty(self.m, ty)
                    .ok_or_else(|| self.unsupported("this parameter as an actor", o))?;
                Ok((slot.offset, a))
            }
            _ => Err(self.unsupported("this parameter as an actor", o)),
        }
    }

    /// A frame local holding a reference: its place and the actor type.
    pub(crate) fn actor_local(
        &self,
        slot: ast::LocalSlot,
        ty: &ast::Type,
        o: &Origin,
    ) -> Result<(u16, crate::frames::ActorTy), LowerError> {
        let a = ref_ty(self.m, ty).ok_or_else(|| self.unsupported("this local as an actor", o))?;
        match self.frame_local(slot, o)?.as_slice() {
            // Its address leaf, before any generation (refs.rs).
            [Operand::Abs { address, .. }, ..] => Ok((*address, a)),
            _ => Err(self.unsupported("this local as an actor", o)),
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
    /// its slot, and a value below a computed index copied from where it
    /// lies (computed_copies.rs). `dst` is a place `value` cannot name.
    pub(crate) fn copy_into(
        &mut self,
        o: &Origin,
        dst: Vec<Operand>,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        // A one-element array is leaves too; one read below an index is
        // `index_into`'s, which takes a single destination.
        if let [d] = dst.as_slice()
            && !crate::composite::is_composite(&value.ty)
            && (!crate::composite::is_array(&value.ty)
                || matches!(value.kind, ast::ExprKind::Index { .. }))
        {
            return self.expr_into(value, d.clone());
        }
        let src = match user_call(value) {
            Some(c) => self.call_ret(o, c)?,
            None => match self.computed_in_place(value)? {
                Some(src) => src,
                None => self.parts(value)?,
            },
        };
        // A value whose leaves hold a wide text's run cannot fit a
        // narrower place, a routine's local or its `ret`: refuse it rather
        // than cut it to its descriptor. The reach is the value's leaves,
        // not its type (review rv226 F9, rv230 F1).
        if src.len() > dst.len() {
            return Err(self.unsupported(NARROW_TEXT, o));
        }
        for (d, s) in dst.into_iter().zip(src) {
            if d != s {
                self.op(o, Op::Copy { dst: d, src: s });
            }
        }
        Ok(())
    }

    /// `return` in a routine (T5, its value into the frame's `ret` slot),
    /// leaving a `for` over a pool first (its pushed base; review rv124
    /// F3); in an inlined `proc`, the end of its body (F4).
    pub(crate) fn return_stmt(
        &mut self,
        o: &Origin,
        value: Option<&ast::Expr>,
    ) -> Result<(), LowerError> {
        if let Some(&(exit, in_for, races)) = self.inline_exits.last() {
            self.placed_value(o, value)?;
            if self.item.is_some() && !in_for {
                self.op(o, Op::LeaveFor);
            }
            // A task's `return` leaves the races it entered first.
            if let Some(from) = races.filter(|&r| r < self.in_race.len()) {
                return self.task_return(o, exit, from);
            }
            self.finish(o, Term::Goto(exit));
            return Ok(());
        }
        if self.routine.is_none() {
            return Err(self.unsupported("`return` outside a proc or fn", o));
        }
        if let Some(v) = value {
            let ret = self.own_frame(o)?.ret.ok_or_else(|| {
                LowerError::Internal("a value returned from a proc with none".into())
            })?;
            self.copy_into(o, abs_leaves(&ret), v)?;
        }
        // The value, which may read the item, is stored first.
        if self.item.is_some() {
            self.op(o, Op::LeaveFor);
        }
        self.finish(o, Term::Return);
        Ok(())
    }

    /// Whether a name is a routine's parameter or frame local.
    pub(crate) fn in_frame(&self, n: &Name) -> bool {
        self.framed() && matches!(n, Name::Param(_) | Name::Local(_))
    }
}
