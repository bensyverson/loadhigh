//! What the names of one body hold, for storage.rs: each parameter's type
//! and whether it is `inout`, each local's type, and what `it` is where
//! the walk stands.
//!
//! The checker types each local in its scope but does not record it, so
//! this reads the binders again (binders.rs), flow-insensitively: a local
//! name has a type only when every binding of that name in the body has
//! the same known type, and is Unknown otherwise. Shadowing can then never
//! give a name a wrong type, only none, and an Unknown type is read on the
//! safe side (storage.rs). The binders are the ones the checker binds:
//! `let`, `var`, `for`, `if let` and `match` patterns, an `on hit K as b`
//! binder and an event's parameters.

use std::collections::HashMap;

use ldh_syntax::ast::Node;

use super::body::{Body, BodyKind};
use crate::builtins;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// The names a body's places start from.
pub(crate) struct Scope<'p, 'a> {
    pub program: &'p CheckedProgram<'a>,
    pub file: usize,
    /// The actor whose bare fields and `self` the body names.
    pub actor: Option<&'a str>,
    /// The scene whose bare fields the body names.
    pub scene: Option<&'a str>,
    /// Each parameter's type and whether it is `inout`.
    params: HashMap<&'a str, (Ty, bool)>,
    /// Each local's type, None where its bindings disagree or are unknown.
    locals: HashMap<&'a str, Option<Ty>>,
    /// Whether every binding of each local is a `let` of ROM data.
    rom: HashMap<&'a str, bool>,
    /// The element type of each any/all predicate the walk has entered,
    /// and which one `it` names where the walk stands (None outside one).
    its: Vec<Ty>,
    it: Option<usize>,
}

impl<'p, 'a> Scope<'p, 'a> {
    /// The scope of `body`.
    pub fn of_body(program: &'p CheckedProgram<'a>, body: &Body<'a>) -> Self {
        let mut s = Scope::bare(program, body.file, body.actor, body.scene);
        if matches!(body.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task)
            && let Some(sig) = program.symbols.callable(body.name)
        {
            for p in &sig.params {
                s.params.insert(p.name, (p.ty.clone(), p.marked));
            }
        }
        if let Some((binder, kind)) = body.hit {
            let ty = match program.symbols.def(kind) {
                Some(Def::Kind) => Ty::Kind(kind.to_owned()),
                Some(Def::Protocol) => Ty::Protocol(kind.to_owned()),
                _ => Ty::Unknown,
            };
            s.bind(binder, ty);
        }
        for p in &body.event_params {
            s.bind(p, Ty::Unknown);
        }
        for st in &body.stmts {
            s.binders(st.syntax());
        }
        // A default's expression may bind (`[for i in 0..4: i]`).
        if body.kind == BodyKind::Default {
            for &c in &body.conds {
                s.binders(c);
            }
        }
        s
    }

    /// A scope with no parameters or locals: an owner's field defaults.
    pub fn bare(
        program: &'p CheckedProgram<'a>,
        file: usize,
        actor: Option<&'a str>,
        scene: Option<&'a str>,
    ) -> Self {
        Scope {
            program,
            file,
            actor,
            scene,
            params: HashMap::new(),
            locals: HashMap::new(),
            rom: HashMap::new(),
            its: Vec::new(),
            it: None,
        }
    }

    /// Parameter `name`'s type and whether it is `inout`.
    pub fn param(&self, name: &str) -> Option<&(Ty, bool)> {
        self.params.get(name)
    }

    /// Local `name`'s type: Unknown unless every binding agrees.
    pub fn local(&self, name: &str) -> Ty {
        self.locals
            .get(name)
            .cloned()
            .flatten()
            .unwrap_or(Ty::Unknown)
    }

    /// Whether `name` is bound as a local or a parameter anywhere in the
    /// body.
    pub fn is_local(&self, name: &str) -> bool {
        self.locals.contains_key(name) || self.params.contains_key(name)
    }

    /// Whether `name` is both a parameter and bound by a statement of the
    /// body, so which one a use names depends on where it stands.
    pub fn param_and_local(&self, name: &str) -> bool {
        self.locals.contains_key(name) && self.params.contains_key(name)
    }

    /// Whether every binding of local `name` is a `let` of ROM data.
    pub fn rom_local(&self, name: &str) -> bool {
        self.rom.get(name).copied().unwrap_or(false)
    }

    /// The type the checker gave expression node `n`, Unknown if none.
    pub fn ty(&self, n: Node<'_>) -> Ty {
        self.program
            .expr_types
            .get(&NodeKey::of(self.file, n))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    /// Opens an any/all predicate over elements of type `ty`, returning
    /// the index [`Scope::set_it`] takes inside it.
    pub fn open_it(&mut self, ty: Ty) -> usize {
        self.its.push(ty);
        self.its.len() - 1
    }

    /// Which predicate `it` names where the walk now stands.
    pub fn set_it(&mut self, it: Option<usize>) {
        self.it = it;
    }

    /// What `it` names here: None outside a predicate, Some(Unknown)
    /// inside one over elements this cannot type.
    pub fn it(&self) -> Option<&Ty> {
        self.it.map(|i| &self.its[i])
    }

    pub(super) fn bind(&mut self, name: &'a str, ty: Ty) {
        self.bind_as(name, ty, false);
    }

    /// Binds `name` to ROM data of type `ty`.
    pub(super) fn bind_rom(&mut self, name: &'a str, ty: Ty) {
        self.bind_as(name, ty, true);
    }

    fn bind_as(&mut self, name: &'a str, ty: Ty, rom: bool) {
        let ty = ty.is_known().then_some(ty);
        self.locals
            .entry(name)
            .and_modify(|t| {
                if *t != ty {
                    *t = None;
                }
            })
            .or_insert(ty);
        self.rom
            .entry(name)
            .and_modify(|r| *r &= rom)
            .or_insert(rom);
    }
}

impl Scope<'_, '_> {
    /// What bare name `name` resolves to, as the checker would resolve it
    /// in this body; None where that cannot be told.
    pub(super) fn resolve(&self, name: &str) -> Option<Resolution> {
        let syms = &self.program.symbols;
        let owner_field = self.actor.map_or_else(
            || self.scene.and_then(|s| syms.scenes.get(s)),
            |a| syms.kinds.get(a).map(|k| &k.fields),
        );
        let is_owner_field = owner_field.is_some_and(|fs| fs.iter().any(|f| f.name == name));
        let is_actor_field = self.actor.is_some() && builtins::actor_field(name).is_some();
        let def = syms.def(name);
        let builtin = builtins::value(name).is_some();
        if self.is_local(name) {
            // A parameter also bound by a statement is the parameter
            // before the binding and the local after it.
            if is_owner_field
                || is_actor_field
                || def.is_some()
                || builtin
                || self.param_and_local(name)
            {
                return None;
            }
            return Some(if self.param(name).is_some() {
                Resolution::Param
            } else {
                Resolution::Local
            });
        }
        if is_owner_field {
            return Some(Resolution::OwnerField);
        }
        if name == "self" && self.actor.is_some() {
            return Some(Resolution::Builtin);
        }
        if is_actor_field {
            return Some(Resolution::ActorField);
        }
        if let Some(d) = def {
            return Some(Resolution::Item(d));
        }
        builtin.then_some(Resolution::Builtin)
    }
}
