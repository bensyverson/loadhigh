//! Binding a local (design part 12 ▸ The typed AST, guarantee 3): the
//! resolver's slot for a binder, its type in the frame, and its
//! declaration among the body's locals; and the names an `if let NAME` or
//! `guard let NAME` narrows, which the resolver leaves naming the binding
//! they unwrap (resolve/stmt.rs ▸ rebind_unwrap), so the elaborator gives
//! the narrowed value a slot of its own and reads it there.

use ldh_ir::ast::{Binder, FileId, Hidden, Local, LocalSlot, Mutability, Origin, Span, Type};

use super::super::resolve::{Res, Slot};
use super::super::tree::{Ident, Temp};
use super::{Elab, Reported};

impl<'a> Elab<'a, '_> {
    /// The slot the resolver gave the binder named by `id`.
    pub(super) fn binder_slot(&self, id: Ident<'a>) -> Option<Slot> {
        let key = (self.frame.file, id.span.start, id.span.end);
        self.names.binders.get(&key).copied()
    }

    /// The slot the resolver gave hidden local `t` of the current item.
    pub(super) fn temp_slot(&self, t: Temp) -> Option<Slot> {
        let key = (self.frame.file, self.frame.item_start, t.0);
        self.names.temps.get(&key).copied()
    }

    /// A read of a binder left unbound by a fault reported where it was
    /// bound ([`super::Frame::untyped`]): Unknown, which silences what
    /// would follow (part 12 ▸ Unknown is poison).
    #[inline(never)]
    pub(super) fn untyped_poisoned(&self, res: Res) -> Option<Reported> {
        let (Res::Local(s) | Res::Temp(s)) = res else {
            return None;
        };
        self.frame.untyped.contains(&s).then(Reported::issued)
    }

    /// The names pattern `p` binds, left unbound by an error in their
    /// value: each reads Unknown after it, as an untyped event's binders
    /// do (part 12 ▸ Unknown is poison; review rv51 F5: a binder copied
    /// into a local was a checker defect at the local's use).
    pub(super) fn poison_binders(&mut self, p: &super::super::stmt::Pattern<'a>) {
        use super::super::stmt::PatternKind;
        let mut stack = vec![p];
        while let Some(p) = stack.pop() {
            match &p.kind {
                PatternKind::Name(id) => {
                    if let Some(s) = self.binder_slot(*id) {
                        self.frame.untyped.insert(s);
                    }
                }
                // A chain's hidden local (`ps[1]?.a = 2` past a refused
                // pool, review rv77b F1).
                PatternKind::Temp(t) => {
                    if let Some(s) = self.temp_slot(*t) {
                        self.frame.untyped.insert(s);
                    }
                }
                PatternKind::Path { subs, .. } | PatternKind::Member { subs, .. } => {
                    stack.extend(subs.iter().flatten());
                }
                PatternKind::Tuple(subs) => stack.extend(subs),
                _ => {}
            }
        }
    }

    /// The binders of a `let` or `var` whose value was refused: of its
    /// `written` type when it has one, so a later fault at a use is its own
    /// error (review rv54 F3; part 12 ▸ Unknown is poison only for what
    /// follows from the fault), else reading Unknown.
    pub(super) fn refused_binders(
        &mut self,
        p: &super::super::stmt::Pattern<'a>,
        written: Option<Type>,
        mutability: Mutability,
    ) {
        let bound = written.is_some_and(|t| self.bind_one(p, t, mutability).is_ok());
        if !bound {
            self.poison_binders(p);
        }
    }

    /// A slot no resolver binder took: a `_` binder's, or a narrowed
    /// name's.
    pub(super) fn fresh_slot(&mut self) -> Slot {
        let s = Slot(self.frame.next_slot);
        self.frame.next_slot += 1;
        s
    }

    /// A hidden origin at `span` of the current file: a binder's name is a
    /// token, which has no CST node.
    pub(super) fn token_origin(&self, span: Span) -> Origin {
        Origin::hidden(FileId(self.frame.file), span, Hidden::Implied)
    }

    /// Declares slot `s` a local named `name` of type `ty`, bound at
    /// `origin`: its type in the frame, its declaration in the body.
    pub(super) fn declare(
        &mut self,
        s: Slot,
        name: Option<&str>,
        ty: Type,
        mutability: Mutability,
        origin: Origin,
    ) -> Binder {
        self.frame.locals.insert(s, ty.clone());
        if mutability == Mutability::Let {
            self.frame.fixed.insert(s);
        }
        let i = s.0 as usize;
        if self.frame.decl_locals.len() <= i {
            self.frame.decl_locals.resize(i + 1, None);
        }
        self.frame.decl_locals[i] = Some(Local {
            name: name.map(str::to_owned),
            ty,
            mutability,
        });
        Binder {
            slot: LocalSlot(s.0),
            origin,
        }
    }

    /// Declares the binder named `id` (its resolver slot) of type `ty`.
    pub(super) fn declare_named(
        &mut self,
        id: Ident<'a>,
        ty: Type,
        mutability: Mutability,
        origin: Origin,
    ) -> Result<Binder, Reported> {
        match self.binder_slot(id) {
            Some(s) => Ok(self.declare(s, Some(id.text), ty, mutability, origin)),
            // `_` binds nothing the resolver keeps a slot for.
            None if id.text == "_" => {
                let s = self.fresh_slot();
                Ok(self.declare(s, None, ty, mutability, origin))
            }
            None => Err(self.defect(origin, format!("a binder with no slot: {}", id.text))),
        }
    }

    /// Declares hidden local `t` of type `ty`.
    pub(super) fn declare_temp(
        &mut self,
        t: Temp,
        ty: Type,
        origin: Origin,
    ) -> Result<Binder, Reported> {
        match self.temp_slot(t) {
            Some(s) => Ok(self.declare(s, None, ty, Mutability::Let, origin)),
            None => Err(self.defect(origin, format!("a hidden local with no slot: %{}", t.0))),
        }
    }

    /// Narrows the binding `res` names to a new `let` slot of type `ty`
    /// until [`Self::unnarrow`] drops it: an `if let NAME` or `guard let
    /// NAME`.
    pub(super) fn narrow(&mut self, res: Res, name: &str, ty: Type, origin: Origin) -> Binder {
        let s = self.fresh_slot();
        let b = self.declare(s, Some(name), ty.clone(), Mutability::Let, origin);
        self.frame.narrowed.push((res, b.slot, ty, origin));
        b
    }

    /// Drops the narrowings made since there were `n`.
    pub(super) fn unnarrow(&mut self, n: usize) {
        self.frame.narrowed.truncate(n);
    }

    /// The slot and type a narrowing gives the binding `res` names.
    pub(super) fn narrowed_as(&self, res: Res) -> Option<(LocalSlot, Type)> {
        self.frame
            .narrowed
            .iter()
            .rev()
            .find(|(r, ..)| *r == res && narrows(res))
            .map(|(_, s, t, _)| (*s, t.clone()))
    }

    /// Where the clause that narrowed the binding `res` names names it.
    pub(super) fn narrowed_at(&self, res: Res) -> Option<Origin> {
        self.frame
            .narrowed
            .iter()
            .rev()
            .find(|(r, ..)| *r == res && narrows(res))
            .map(|(.., o)| *o)
    }

    /// Notes that an `if let NAME` or `guard let NAME` named the field or
    /// top-level `var` `res` resolves to, written at `origin`
    /// (D-UNWRAP-NOT-LOCAL): an entry of the narrowings with no slot, which
    /// no read takes for its binder (its `Res` names no one declaration)
    /// and which is dropped with them.
    pub(super) fn narrow_field(&mut self, res: Res, ty: Type, origin: Origin) {
        self.frame
            .narrowed
            .push((res, LocalSlot(u32::MAX), ty, origin));
    }

    /// Whether an `if let` or `guard let` in a scope open here named the
    /// field or top-level `var` written `key` (a field path without
    /// `self.`, optional_judge.rs ▸ field_key).
    pub(super) fn field_unwrapped(&self, key: &str) -> bool {
        self.frame
            .narrowed
            .iter()
            .any(|(r, .., o)| !narrows(*r) && self.text(*o).trim() == key)
    }
}

/// Whether a narrowing of the binding `res` names gives it a slot: a local
/// or a parameter.
fn narrows(res: Res) -> bool {
    matches!(res, Res::Local(_) | Res::Param(_))
}
