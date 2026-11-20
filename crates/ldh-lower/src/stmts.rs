//! The statements Pong brings beyond the order programs (leaf rFk4FV): a
//! whole `pos` assigned, a spawn with an `else` or a `guard let`, `play`
//! (K11), and a `proc` call, inlined.

use ldh_ir::ast::{self, Callee, Clause, ExprKind, Name, Origin, PatternKind, StmtKind};
use ldh_ir::lir::{Cond, Op, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `place = value`; a record or vector a leaf at a time (parts.rs).
    pub(crate) fn assign(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        if let ast::PlaceBase::Name(ast::Name::Part { sprite, part }) = place.base {
            return self.part_set(o, sprite, part, value);
        }
        // Through a reference a script holds: the value first (script_refs.rs).
        if self.through_script_ref(place) && !is_anim(&place.ty) {
            return self.assign_through_script_ref(o, place, value);
        }
        // A place below a computed index, or a whole value read below one
        // (indexed.rs); a `var` array of scalars' element is `StoreAt`'s.
        let simple = matches!(place.base, ast::PlaceBase::Name(Name::Global(_)))
            && matches!(place.segs.as_slice(), [ast::PlaceSeg::Index { base_ty, .. }]
                if crate::composite::array_of(base_ty).is_some());
        let whole = crate::composite::is_composite(&place.ty)
            || crate::composite::is_array(&place.ty)
            || self.checked_ref(&place.ty);
        let value_computed =
            whole && crate::indexed::chain(value).is_some_and(|(_, segs)| self.computed(&segs));
        if !is_anim(&place.ty) && ((self.place_computed(place) && !simple) || value_computed) {
            return self.assign_chain(o, place, value);
        }
        if whole {
            return self.assign_parts(o, place, value);
        }
        if self.assign_at(o, place, value)? {
            return Ok(());
        }
        let dst = self.place(place)?;
        if is_anim(&place.ty) {
            let v = self.anim_value(value)?;
            return self.anim_store(o, dst, v);
        }
        self.expr_into(value, dst)
    }

    /// A spawn that runs `otherwise` when it finds no slot (K3's `HL` = 0).
    pub(crate) fn spawn_else(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let ok = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
        self.spawn(o, spawn, Some(ok.clone()))?;
        let (made, full) = (self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Truthy(ok),
                then: made,
                otherwise: full,
            },
        );
        self.enter(full);
        self.block(otherwise)?;
        if self.is_open() {
            self.finish(o, Term::Goto(made));
        }
        self.enter(made);
        Ok(())
    }

    /// `guard let r = spawn K(…) else { … }`, `K` a single kind no `kill`
    /// in the program can end: `r` then always names `K`'s one slot, so its
    /// fields are that slot's (K7) and it needs no storage or generation
    /// check (K5).
    pub(crate) fn guard(
        &mut self,
        o: &Origin,
        clauses: &[Clause],
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let [Clause::Let { pattern, value }] = clauses else {
            return Err(self.unsupported("a `guard` other than one `let` clause", o));
        };
        if crate::unions::is_union(&value.ty) {
            return self.guard_variant(o, pattern, value, otherwise);
        }
        if let (PatternKind::Bind(b), ExprKind::Call(c)) = (&pattern.kind, &value.kind)
            && c.callee == Callee::Ring(ast::RingOp::Pop)
        {
            return self.ring_pop_guard(o, b.slot, c, otherwise);
        }
        if !matches!(value.kind, ExprKind::Spawn(_))
            && crate::calls::ref_ty(self.m, &value.ty).is_some()
        {
            return self.guard_ref(o, pattern, value, otherwise);
        }
        let (PatternKind::Bind(b), ExprKind::Spawn(spawn)) = (&pattern.kind, &value.kind) else {
            let what = format!("a `guard let` of {}", crate::naming::expr_kind(&value.kind));
            return Err(self.unsupported(&what, o));
        };
        let (ast::Spawned::Kind(k), ast::SpawnTarget::Single) = (spawn.kind, spawn.into) else {
            return Err(self.unsupported("a reference to a pooled actor", o));
        };
        if crate::ends::actors_end(self.m) {
            return Err(self.unsupported(
                "a reference to an actor a `kill` can end (or a `recycle` pool, or a spawn point's despawn; K5's generation check)",
                o,
            ));
        }
        self.spawn_else(o, spawn, otherwise)?;
        let kind = self.m.kind_ix(k);
        self.single_refs.insert(b.slot.0, kind);
        Ok(())
    }

    /// K11: `play` of a sound effect named by its declaration.
    pub(crate) fn play(&mut self, o: &Origin, e: &ast::Expr) -> Result<(), LowerError> {
        let ExprKind::Name(Name::Asset(id)) = e.kind else {
            // A handle: the sound it names (sfx_handles.rs).
            return self.play_handle(o, e);
        };
        if self.m.p.assets[id.index()].kind != ast::AssetKind::Sfx {
            return Err(self.unsupported("a `play` of a song", o));
        }
        self.play_sound(o, id)
    }

    /// K11: `play` of sound effect `id`.
    pub(crate) fn play_sound(&mut self, o: &Origin, id: ast::AssetId) -> Result<(), LowerError> {
        let n = crate::sfx_handles::number(self.m.p, id);
        let n = u8::try_from(n).map_err(|_| self.unsupported("a 256th sound effect", o))?;
        crate::played::mark(self, o, id)?;
        if crate::effects::sounds(self.m.p, id) {
            self.op(o, Op::Play(n));
        }
        Ok(())
    }

    /// A `proc` call: one with no parameters, locals or value inlined (its
    /// body runs as the caller's own statements, as K1's call would), any
    /// other through K1 (calls.rs).
    pub(crate) fn call_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        match c.callee {
            Callee::Proc(id) | Callee::Fn(id)
                if !crate::frames::inlined(&self.m.p.callables[id.index()]) =>
            {
                self.call(o, c)?;
                Ok(())
            }
            Callee::Proc(id) => {
                let decl = &self.m.p.callables[id.index()];
                if self.inlining.contains(&id.index()) {
                    return Err(self.unsupported("a recursive `proc` call", o));
                }
                self.inlining.push(id.index());
                let exit = self.new_block(o);
                self.inline_exits.push((exit, self.item.is_some(), None));
                let done = self.block(&decl.body.block);
                self.inline_exits.pop();
                self.inlining.pop();
                done?;
                if self.is_open() {
                    self.finish(o, Term::Goto(exit));
                }
                self.enter(exit);
                Ok(())
            }
            Callee::Builtin(ast::Builtin::Center) => self.center_stmt(o, c),
            Callee::Ring(ast::RingOp::Push) => self.ring_push(o, c),
            Callee::Builtin(ast::Builtin::Settile) => self.settile(o, c),
            Callee::Builtin(ast::Builtin::ClearEdits) => self.clear_edits(o, c),
            Callee::Builtin(ast::Builtin::Clear(layer)) => self.clear_stmt(o, layer),
            Callee::Builtin(ast::Builtin::Blit) => Err(self.unsupported(
                "a call of the built-in `blit` as a statement (ldh-assets converts no picture, so the ROM holds no picture's tiles)",
                o,
            )),
            Callee::Builtin(ast::Builtin::Save | ast::Builtin::Restore) => self.save_stmt(o, c),
            _ => {
                let what = format!(
                    "a call of {} as a statement",
                    crate::naming::callee(&c.callee)
                );
                Err(self.unsupported(&what, o))
            }
        }
    }
}

/// Whether a place holds an actor's animation (`anim`, which may be none).
fn is_anim(t: &ast::Type) -> bool {
    match t {
        ast::Type::Anim(_) => true,
        ast::Type::Optional(t) => matches!(**t, ast::Type::Anim(_)),
        _ => false,
    }
}

/// A statement's name in a refusal.
pub(crate) fn stmt_name(s: &StmtKind) -> &'static str {
    match s {
        StmtKind::Race { .. } => "`race`",
        StmtKind::Par { .. } => "`par`",
        StmtKind::Await(ast::Wait::Fade { .. }) => "`await fade`",
        StmtKind::Await(_) => "`await`",
        StmtKind::Call(_) => "a call",
        StmtKind::Cut { .. } => "`cut`",
        StmtKind::Suspend {
            which: ast::Suspended::Others,
            ..
        } => "`suspend others`",
        StmtKind::Suspend { .. } => "a named `suspend`",
        StmtKind::Emit { .. } => "`emit`",
        StmtKind::Match { .. } => "`match`",
        StmtKind::Repeat { .. } => "`repeat`",
        StmtKind::Guard { .. } => "`guard`",
        StmtKind::Destructure { .. } => "a destructuring `let`",
        StmtKind::Spawn {
            otherwise: Some(_), ..
        } => "a spawn with `else`",
        StmtKind::Spawn { .. } => "a spawn",
        StmtKind::Goto {
            seamless: Some(_), ..
        } => "`goto … seamless`",
        StmtKind::Goto { .. } => "`goto`",
        StmtKind::Kill(ast::KillTarget::SelfActor) => "`kill`",
        StmtKind::Kill(_) => "a `kill` of another actor",
        StmtKind::Play(_) | StmtKind::Music(_) => "sound",
        StmtKind::Text(_) => "text",
        StmtKind::Anim(_) => "`anim`",
        StmtKind::AllowTear(_) => "`allow tear`",
        StmtKind::Test(_) => "a test statement",
        _ => "this statement",
    }
}
