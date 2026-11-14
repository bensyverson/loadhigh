//! The order a bare name looks in, per position, as today's checker looks:
//! a value (expr.rs ▸ name_value), the base of a field read (members.rs ▸
//! field), `map NAME` (expr.rs ▸ def_name), an assignable place's base
//! (write.rs ▸ place) and a callee (expr.rs ▸ call). They differ in what
//! they skip and in what is D-UNKNOWN-NAME, so each is its own rule.

use crate::builtins;
use crate::symbols::Def;

use super::super::scope::{OwnerCtx, owner_has_field};
use super::{Res, Resolver};

impl<'a> Resolver<'a, '_> {
    /// A local, then a field of the owner, then (in an actor) `self` and
    /// its root `Actor` fields; None past those.
    pub(super) fn near(&self, name: &str) -> Option<Res> {
        if let Some(l) = self.scopes.get(name) {
            return Some(l.res());
        }
        if owner_has_field(self.syms, self.owner, name) {
            return Some(Res::OwnerField);
        }
        if matches!(self.owner, OwnerCtx::Actor(_)) {
            if name == "self" {
                return Some(Res::SelfActor);
            }
            if builtins::actor_field(name).is_some() {
                return Some(Res::ActorField);
            }
        }
        None
    }

    /// A frame or animation of the enclosing actor's sprite, a constant of
    /// the sprite named bare (03 ▸ Asset handles).
    fn own_sprite_look(&self, name: &str) -> bool {
        let OwnerCtx::Actor(k) = self.owner else {
            return false;
        };
        let sprite = self.syms.kinds.get(k).and_then(|k| k.sprite);
        sprite.is_some_and(|s| self.syms.sprite_look_of(s, name).is_some())
    }

    fn builtin(&self, name: &str) -> bool {
        builtins::value(name).is_some()
            || builtins::CALLABLES.contains(&name)
            || self.own_sprite_look(name)
    }

    /// A bare name read as a value; [`Res::Unknown`] when it names nothing.
    pub fn value_res(&self, name: &str) -> Res {
        if let Some(r) = self.near(name) {
            return r;
        }
        self.def_res(name)
    }

    /// A declaration or a built-in, past the locals and fields.
    fn def_res(&self, name: &str) -> Res {
        if let Some(d) = self.syms.def(name) {
            return Res::Item(d);
        }
        if self.builtin(name) {
            return Res::Builtin;
        }
        Res::Unknown
    }

    /// The base of `base.f`: a declaration unless a local, a field or
    /// `self` hides it, so an actor's own field does not; `held` and its
    /// kin are a set of buttons there.
    pub fn field_base_res(&self, name: &str) -> Res {
        let shadowed = self.scopes.get(name).is_some()
            || owner_has_field(self.syms, self.owner, name)
            || name == "self";
        if !shadowed {
            if let Some(d) = self.syms.def(name) {
                return Res::Item(d);
            }
            if builtins::INPUTS.contains(&name) {
                return Res::Builtin;
            }
        }
        self.value_res(name)
    }

    /// `map NAME`: a declaration or a built-in only. A local or a field
    /// there is no error, and is not recorded (None).
    pub fn map_res(&self, name: &str) -> Option<Res> {
        match self.def_res(name) {
            Res::Unknown if self.near(name).is_some() || self.own_sprite_look(name) => None,
            r => Some(r),
        }
    }

    /// An assignable place's base: as a value, but a built-in callable or a
    /// sprite's look is no place, so it is unknown there.
    pub fn place_res(&self, name: &str) -> Res {
        if let Some(r) = self.near(name) {
            return r;
        }
        if let Some(d) = self.syms.def(name) {
            return Res::Item(d);
        }
        if builtins::value(name).is_some() {
            return Res::Builtin;
        }
        Res::Unknown
    }

    /// A callee named bare: a local or a field (which hide a declaration),
    /// a declaration, or a built-in callable; an actor's own field or a
    /// built-in value is no callee, so it is unknown there.
    pub fn callee_res(&self, name: &str) -> Res {
        if let Some(l) = self.scopes.get(name) {
            return l.res();
        }
        if owner_has_field(self.syms, self.owner, name) {
            return Res::OwnerField;
        }
        if let Some(d) = self.syms.def(name) {
            return Res::Item(self.imported(name, d));
        }
        if builtins::CALLABLES.contains(&name) {
            return Res::Builtin;
        }
        Res::Unknown
    }

    /// A name `use std.m { f }` brought, as the std member's own
    /// declaration when its module is embedded (std_members.rs ▸
    /// imported_callee).
    fn imported(&self, name: &str, d: Def) -> Def {
        if d != Def::Imported {
            return d;
        }
        let member = self
            .syms
            .imports
            .get(name)
            .and_then(|m| m.first())
            .and_then(|(_, module)| self.syms.std_member(module, name));
        member.map_or(d, |(_, def)| def)
    }
}
