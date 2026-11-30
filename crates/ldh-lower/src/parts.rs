//! Values with more than one leaf (composite.rs) as their operands: a
//! record- or vector-typed field, `var`, scene field, local or constant, a
//! field path into one, a record construction or a vector, and the copy
//! that assigns one (patterns.md M1, a leaf at a time).

use ldh_ir::ast::{self, ExprKind, Name, Origin, PlaceSeg};
use ldh_ir::lir::{Op, Operand, ScriptOwner, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{field_range, fold_leaves_in, is_array, is_composite};
use crate::statics::Slot;

impl Lower<'_> {
    /// A slot of the current owner's (or, in a `for` body, of the owner
    /// through the saved base) as its leaves' operands.
    pub(crate) fn own_leaves(&self, slot: &Slot) -> Vec<Operand> {
        slot.leaves
            .iter()
            .map(|l| {
                let (offset, ty) = (slot.offset + l.rel, l.ty);
                if self.item.is_some() {
                    Operand::Saved { offset, ty }
                } else {
                    Operand::Base { offset, ty }
                }
            })
            .collect()
    }

    fn abs_leaves(base: u16, slot: &Slot) -> Vec<Operand> {
        slot.leaves
            .iter()
            .map(|l| Operand::Abs {
                address: base + slot.offset + l.rel,
                ty: l.ty,
            })
            .collect()
    }

    /// The leaves of the value name `n` holds, any type with leaves.
    pub(crate) fn name_parts(
        &mut self,
        n: &Name,
        ty: &ast::Type,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        if self.in_frame(n) {
            return match n {
                Name::Param(i) => self.param_parts(*i, o),
                Name::Local(slot) => self.frame_local(*slot, o),
                _ => unreachable!("in_frame names a parameter or local"),
            };
        }
        if !is_composite(ty) && !is_array(ty) && !self.checked_ref(ty) {
            return Ok(vec![self.name_operand(n, o)?]);
        }
        Ok(match n {
            Name::OwnerField(_) if self.routine.is_some() => {
                return Err(self.unsupported("an owner's field in a proc or fn", o));
            }
            Name::OwnerField(f) => match self.owner {
                ScriptOwner::Kind(k) => self.own_leaves(&self.statics.kind_slot(k, *f)?.clone()),
                ScriptOwner::Scene(s) => {
                    self.own_leaves(&self.statics.scene_fields[s][f.index()].clone())
                }
            },
            Name::SceneField(s, f) => {
                let s = self.m.scene_ix(*s);
                let slot = self.statics.scene_fields[s][f.index()].clone();
                if self.owner == ScriptOwner::Scene(s) && self.routine.is_none() {
                    self.own_leaves(&slot)
                } else {
                    // A scene's record is at the union's start in every arm.
                    Self::abs_leaves(self.statics.union_start, &slot)
                }
            }
            Name::Global(g) => match self.statics.vars.get(&g.0) {
                Some(slot) => Self::abs_leaves(0, slot),
                None => {
                    let d = &self.m.p.globals[g.index()];
                    let values = d
                        .value
                        .as_ref()
                        .and_then(|v| fold_leaves_in(self.m.p, v, self.m.refs))
                        .ok_or_else(|| self.unsupported("a top-level `let` it cannot fold", o))?;
                    values
                        .into_iter()
                        .map(|v| Operand::Imm {
                            value: v.raw(),
                            ty: v.ty(),
                        })
                        .collect()
                }
            },
            Name::Local(slot) => match self.local_parts.get(&slot.0) {
                Some(parts) => parts.clone(),
                // A reference in the checked form comes here (expr.rs's
                // refusals of a local).
                None if self.binders.contains(&slot.0) => {
                    return Err(self.unsupported("a use of an `on hit` binder", o));
                }
                None => return Err(self.unsupported("this record- or vector-typed local", o)),
            },
            // A table's rows, constants (table_rows.rs).
            Name::Table(t) => self.table_parts(*t, o)?,
            Name::Builtin(ast::BuiltinValue::Camera) if self.statics.camera.is_some() => {
                Self::abs_leaves(0, self.statics.camera.as_ref().expect("kept"))
            }
            _ => {
                let what = format!("{} as a record or vector", crate::naming::name_kind(n));
                return Err(self.unsupported(&what, o));
            }
        })
    }

    /// The leaves of `e`'s value: one operand for a scalar.
    pub(crate) fn parts_unpinned(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        if let ExprKind::Default(d) = &e.kind {
            let d = crate::composite::default_of(self.m.p, d)
                .ok_or_else(|| self.unsupported("this left-out argument", o))?;
            return self.parts(d);
        }
        // An awaited task's value, in its site's frame (tasks.rs).
        if let ExprKind::Await(_) = e.kind {
            return self.awaited_leaves(e);
        }
        // A reference's address and generation (refs.rs).
        if self.checked_ref(&e.ty) {
            return self.ref_parts(e);
        }
        if let ExprKind::ArrayRule { .. } = e.kind {
            return self.rule_parts(e);
        }
        // An `if` of a value with leaves: its sides' into one set of
        // temporaries. A text's copies differ by the place that takes them
        // (text_store.rs), so a value holding one is refused below.
        if let ExprKind::If {
            cond,
            then,
            otherwise,
        } = &e.kind
            && (is_composite(&e.ty) || is_array(&e.ty))
            && !crate::composite::holds_text(self.m.p, &e.ty)
        {
            return self.if_parts(e, cond, [then, otherwise]);
        }
        // A record, union or array below an index (indexed.rs).
        if (is_composite(&e.ty) || is_array(&e.ty))
            && let Some((root, segs)) = crate::indexed::chain(e)
        {
            return self.chain_value(root, &segs, None, o);
        }
        if let (ExprKind::Array(items), true) = (&e.kind, is_array(&e.ty)) {
            let mut out = Vec::new();
            for i in items {
                out.extend(self.parts(i)?);
            }
            return Ok(out);
        }
        if let (ExprKind::Name(n), true) = (&e.kind, is_array(&e.ty)) {
            return self.name_parts(n, &e.ty, o);
        }
        // A field holding an array (another actor's, the actor's own or a
        // record's) and a `fn`'s array, as a record's leaves are.
        if is_array(&e.ty) {
            if let ExprKind::Field { base, field } = &e.kind {
                return self.field_parts(base, *field, o);
            }
            if let Some(c) = crate::calls::user_call(e) {
                return self.call_parts(o, c);
            }
        }
        if !is_composite(&e.ty) {
            return Ok(vec![self.expr(e)?]);
        }
        if let Some(v) = self.vector_parts(e) {
            return v;
        }
        match &e.kind {
            ExprKind::Name(n) => self.name_parts(n, &e.ty, o),
            ExprKind::Field { base, field } => self.field_parts(base, *field, o),
            ExprKind::Vector { x, y } => Ok(vec![self.expr(x)?, self.expr(y)?]),
            // A row standing for its record (table_rows.rs).
            ExprKind::Convert {
                conversion: ast::Conversion::RowRecord,
                value,
            } => match value.ty {
                ast::Type::Row(t, _) => self.row_parts(t, value, None, o),
                _ => Err(LowerError::Internal("a row record of no row".into())),
            },
            // A text stored (text_store.rs).
            ExprKind::Text(_) | ExprKind::Template(_) => self.text_parts(e),
            ExprKind::Call(c) if crate::maps::is_builtin(c, ast::Builtin::PropsAt) => {
                self.props_parts(c, o)
            }
            ExprKind::Call(c) => self.call_parts(o, c),
            ExprKind::Variant { variant, payload } if crate::unions::is_union(&e.ty) => {
                self.variant_parts(e, *variant, payload)
            }
            ExprKind::Record { fields, .. } => {
                // A marked record's text fields are wide (question 996
                // (a)): their values are built at a wide staging value,
                // so a store of the record copies every place's bytes
                // alike. A nested record's own marking decides below it.
                let wide = crate::composite::is_wide(&e.ty);
                let mut out = Vec::new();
                for f in fields {
                    if wide && f.ty == ast::Type::Text {
                        out.extend(self.text_parts_wide(f)?);
                    } else {
                        out.extend(self.parts(f)?);
                    }
                }
                Ok(out)
            }
            _ => {
                let what = format!(
                    "{} as a record or vector",
                    crate::naming::expr_kind(&e.kind)
                );
                Err(self.unsupported(&what, o))
            }
        }
    }

    /// `if cond { then } else { otherwise }`'s leaves, each side copied
    /// into temporaries taken before either, so a side's own work (a call
    /// among it) lies above them.
    fn if_parts(
        &mut self,
        e: &ast::Expr,
        cond: &ast::Expr,
        sides: [&ast::Expr; 2],
    ) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let lays = crate::composite::leaves(self.m.p, &e.ty, self.m.refs).ok_or_else(|| {
            let why = crate::naming::unlaid(self.m.p, &e.ty, self.m.refs);
            self.unsupported(&format!("an `if` expression of {why}"), o)
        })?;
        let (t, f, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
        self.branch(cond, t, f)?;
        let mut out = Vec::new();
        for l in &lays {
            out.push(self.temp_of(l.ty, o)?);
        }
        let keep = self.next_temp;
        for (block, side) in [t, f].into_iter().zip(sides) {
            self.enter(block);
            let src = self.parts(side)?;
            if src.len() != out.len() {
                return Err(self.unsupported("an `if` expression of two shapes", o));
            }
            for (d, s) in out.iter().zip(src) {
                self.op(
                    o,
                    Op::Copy {
                        dst: d.clone(),
                        src: s,
                    },
                );
            }
            self.next_temp = keep;
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
        Ok(out)
    }

    /// `base.field`'s leaves: a slice of a record's or vector's, or an
    /// actor's field.
    pub(crate) fn field_parts(
        &mut self,
        base: &ast::Expr,
        field: ast::FieldIx,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        // A row reads its row record's field (table_rows.rs).
        if let ast::Type::Row(t, _) = base.ty {
            return self.row_parts(t, base, Some(field), o);
        }
        if !is_composite(&base.ty) {
            if let ExprKind::Name(Name::SelfActor) = base.kind
                && let ScriptOwner::Kind(k) = self.owner
            {
                return Ok(self.own_leaves(&self.statics.kind_slot(k, field)?.clone()));
            }
            return self.actor_field(base, field);
        }
        if let Some(c) = crate::calls::user_call(base) {
            let range = field_range(self.m.p, &base.ty, field, self.m.refs)
                .ok_or_else(|| self.unsupported("this field of a record or vector", o))?;
            return self.call_parts_in(o, c, Some(range));
        }
        if let ExprKind::Call(c) = &base.kind
            && crate::maps::is_builtin(c, ast::Builtin::PropsAt)
        {
            return Ok(vec![self.props_field(c, field, o)?]);
        }
        if let Some((root, mut segs)) = crate::indexed::chain(base) {
            segs.push(crate::indexed::Seg::Field(&base.ty, field));
            return self.chain_value(root, &segs, None, o);
        }
        let all = self.parts(base)?;
        let range = field_range(self.m.p, &base.ty, field, self.m.refs)
            .filter(|r| r.end <= all.len())
            .ok_or_else(|| self.unsupported("this field of a record or vector", o))?;
        Ok(all[range].to_vec())
    }

    /// The leaves of a place: one operand for a scalar.
    pub(crate) fn place_parts(&mut self, p: &ast::Place) -> Result<Vec<Operand>, LowerError> {
        let o = &p.origin;
        // An array's element: its leaves at a constant index, through the
        // place cursor at a computed one (indexed.rs).
        if p.segs.iter().any(|s| matches!(s, PlaceSeg::Index { .. })) {
            return self.chain_place(p);
        }
        let mut parts = self.place_root(p)?;
        for seg in &p.segs {
            let PlaceSeg::Field { base_ty, field } = seg else {
                return Err(self.unsupported("a place with an index", o));
            };
            let range = field_range(self.m.p, base_ty, *field, self.m.refs)
                .filter(|r| r.end <= parts.len())
                .ok_or_else(|| self.unsupported("this field of a record or vector", o))?;
            parts = parts[range].to_vec();
        }
        Ok(parts)
    }

    /// `place = value` for a record or vector: every source leaf read
    /// (into a temporary where it may share a byte with a leaf the copy
    /// overwrites first, alias.rs) before the stores, a leaf at a time.
    pub(crate) fn assign_parts(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let dst = self.place_parts(place)?;
        if self.vector_in_place(o, &dst, value)? {
            return Ok(());
        }
        // A call's value straight from its `ret` slot, copied at once.
        let call = crate::calls::user_call(value);
        let one_place = call.is_some() || crate::vectors::is_place(value);
        let mut src = match call {
            Some(c) => self.call_ret(o, c)?,
            None => self.parts(value)?,
        };
        // A value whose leaves hold a wide text's run cannot fit a place
        // laid out narrower: refuse it rather than cut it to its
        // descriptor. The reach is the value's leaves, not its type, so a
        // record built with a saved text's value — 131 leaves over a record
        // laid out as 2 — is refused too (review rv226 F9, rv230 F1).
        if src.len() > dst.len() {
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        // A text stored between places of different widths (question 996
        // (a)): a wide place's 129 copy bytes hold a glyph run's room, and
        // the value's own bytes are its head, copied as they are — the
        // place's descriptor decides how it is read, its own or the
        // glyphs descriptor a restore sets. Into a narrow place from a
        // wide one, whose run cannot fit, the store is refused above.
        if place.ty == ast::Type::Text && dst.len() != src.len() {
            if self.wide_text_place(place) {
                for (d, s) in dst.iter().zip(&src) {
                    if d != s {
                        self.op(
                            o,
                            Op::Copy {
                                dst: d.clone(),
                                src: s.clone(),
                            },
                        );
                    }
                }
                return Ok(());
            }
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        if dst.len() != src.len() {
            return Err(LowerError::Internal(format!(
                "a copy of {} leaves into {}",
                src.len(),
                dst.len()
            )));
        }
        let read_late =
            crate::alias::reads_written(&dst, &src, one_place, self.statics.union_start);
        for i in 0..src.len() {
            if read_late[i] {
                let t = self.temp(&ast::Type::Scalar(src[i].ty()), o)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: t.clone(),
                        src: src[i].clone(),
                    },
                );
                src[i] = t;
            }
        }
        for (d, s) in dst.into_iter().zip(src) {
            if d != s {
                self.op(o, Op::Copy { dst: d, src: s });
            }
        }
        Ok(())
    }

    /// Whether the text place `p`'s leaves are wide (question 996 (a)):
    /// a field of a record or union a saved var's type reaches, or a
    /// `saved` var's own place.
    pub(crate) fn wide_text_place(&self, p: &ast::Place) -> bool {
        match p.segs.last() {
            Some(ast::PlaceSeg::Field { base_ty, .. }) => crate::composite::is_wide(base_ty),
            // An element of a bare text array: no saved var holds one
            // (the format refuses it), so it is narrow.
            Some(_) => false,
            None => match &p.base {
                ast::PlaceBase::Name(Name::Global(g)) => {
                    let d = &self.m.p.globals[g.index()];
                    d.saved
                        && d.mutability == ast::Mutability::Var
                        && crate::composite::holds_text(self.m.p, &d.ty)
                }
                _ => false,
            },
        }
    }

    /// `let x = value` for a record or vector: each leaf copied into a
    /// temporary, so a later store to the source does not change `x`; a
    /// constant leaf stays a constant only where nothing writes `x`
    /// (written.rs), since a store to a constant has no place (review
    /// rv165 F5).
    pub(crate) fn let_parts(
        &mut self,
        o: &Origin,
        slot: ast::LocalSlot,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let mark = self.next_temp;
        let src = self.parts(value)?;
        // Every later read of the local takes its field ranges from the
        // binder's type, so a value wider than that type's layout — one
        // holding a wide text's run, which only a place laid out wide
        // holds — cannot bind it: refuse it by name (review rv230 F1).
        if let Some(lays) = crate::composite::leaves(self.m.p, &value.ty, self.m.refs)
            && src.len() > lays.len()
        {
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        let written = self.written.contains(&slot.0);
        let mut held = Vec::new();
        for s in src {
            // A temporary the value was just computed into, which nothing
            // else names, or a constant no write reaches.
            let fresh = matches!(s, Operand::Tmp { index, .. } if index >= mark);
            if fresh || (!written && matches!(s, Operand::Imm { .. })) {
                held.push(s);
                continue;
            }
            let t = self.temp(&ast::Type::Scalar(s.ty()), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src: s,
                },
            );
            held.push(t);
        }
        self.local_parts.insert(slot.0, held);
        Ok(())
    }
}
