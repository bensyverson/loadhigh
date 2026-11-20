//! What the names of one body hold, for storage.rs: each parameter's type
//! and whether it is `inout`, each local's type, and what `it` is where
//! the walk stands.
//!
//! The checker types each local in its scope but does not record it, so
//! this reads the binders again (binders.rs), flow-insensitively: a local
//! name has a type only when every binding of that name in the body has
//! the same known type, and is Unknown otherwise. Shadowing can then never
//! give a name a wrong type, only none, and an Unknown type is read on the
//! safe side (storage.rs). Which actor or pool parameter's actor a local
//! names is read by scope instead (question 272 (2)): from the binding
//! whose scope holds the use, so a name bound in two sibling blocks keeps
//! each binding's (review rv161 F1). The binders are the ones the checker binds:
//! `let`, `var`, `for`, `if let` and `match` patterns, an `on hit K as b`
//! binder and an event's parameters.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, Node};

use super::body::{Body, BodyKind};
use super::walk::NodeId;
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
    /// Each binding of each local, with the actor or pool parameter whose
    /// actor it names (`for e in es`, `let x = e`): an access through it
    /// is through the parameter (question 272 (2)). A use reads the
    /// binding whose scope holds it ([`Origins::at`]).
    origins: HashMap<&'a str, Origins<'a>>,
    /// The byte range of the scope the binder being recorded binds in
    /// (binders.rs ▸ scope_ends); the whole body outside a statement.
    pub(super) at: (usize, usize),
    /// Where the scope of each binder node of the body ends, by node.
    pub(super) ends: HashMap<NodeId, usize>,
    /// The locals some statement rebinds (`x = e`, `&x`): a `var` of
    /// them carries no origin (binders.rs).
    pub(super) rebound: HashSet<&'a str>,
    /// The element type of each any/all predicate the walk has entered,
    /// the parameter its elements are actors of, if any, and which one
    /// `it` names where the walk stands (None outside one).
    its: Vec<(Ty, Option<&'a str>)>,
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
        // A default's expression may bind (`[for i in 0..4: i]`).
        let conds = if body.kind == BodyKind::Default {
            &body.conds[..]
        } else {
            &[]
        };
        let roots = || {
            body.stmts
                .iter()
                .map(|st| st.syntax())
                .chain(conds.iter().copied())
        };
        for n in roots() {
            s.rebinds(n);
        }
        for n in roots() {
            s.binders(n);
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
            origins: HashMap::new(),
            at: (0, usize::MAX),
            ends: HashMap::new(),
            rebound: HashSet::new(),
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

    /// Opens an any/all predicate over elements of type `ty`, actors of
    /// parameter `origin` if it names one, returning the index
    /// [`Scope::set_it`] takes inside it.
    pub fn open_it(&mut self, ty: Ty, origin: Option<&'a str>) -> usize {
        self.its.push((ty, origin));
        self.its.len() - 1
    }

    /// Whether `name` is a parameter that passes an identity, an actor
    /// (through a kind or a protocol, optional or not) or a pool: one an
    /// access through which the second fact set leaves out (question 272
    /// (2)). An `inout` parameter is the caller's place (`Param`).
    pub fn actor_param(&self, name: &str) -> bool {
        self.params
            .get(name)
            .is_some_and(|(ty, inout)| !inout && passes_identity(ty))
    }

    /// The actor or pool parameter whose actor bare name `name`, resolved
    /// as `res` and used at byte `at`, names: the parameter itself, a
    /// local whose binding there names one of its actors, or `it` in a
    /// predicate over one.
    pub fn name_origin(&self, res: Option<&Resolution>, name: &str, at: usize) -> Option<&'a str> {
        match res {
            Some(Resolution::Param) if self.actor_param(name) => {
                self.params.get_key_value(name).map(|(k, _)| *k)
            }
            Some(Resolution::Local) => self.origins.get(name)?.at(at),
            Some(Resolution::Builtin) | None if name == "it" => self.it.and_then(|i| self.its[i].1),
            _ => None,
        }
    }

    /// The actor or pool parameter whose actor expression `e` names: a
    /// name ([`Scope::name_origin`]), an element of a pool parameter or
    /// its `first`, an actor spawned into one, or any of these in
    /// parentheses (the members pool_members.rs reads).
    pub fn origin(&self, e: Node<'_>) -> Option<&'a str> {
        let pool = |q: &&'a str| matches!(self.params.get(*q), Some((Ty::Array(..), _)));
        match e.kind() {
            NodeKind::NameRef => {
                let w = e.words().next()?;
                self.name_origin(self.resolution(e), w.text, w.token.start)
            }
            NodeKind::ParenExpr => self.origin(e.children().next()?),
            NodeKind::IndexExpr => self.origin(e.children().next()?).filter(pool),
            NodeKind::FieldExpr | NodeKind::OptFieldExpr
                if e.words().next().is_some_and(|w| w.text == "first") =>
            {
                self.origin(e.children().next()?).filter(pool)
            }
            NodeKind::SpawnExpr => {
                let Some(Expr::Spawn(s)) = Expr::cast(e) else {
                    return None;
                };
                let name = s.pool()?;
                self.name_origin(
                    self.resolve(name.text).as_ref(),
                    name.text,
                    name.token.start,
                )
                .filter(pool)
            }
            _ => None,
        }
    }

    /// Which predicate `it` names where the walk now stands.
    pub fn set_it(&mut self, it: Option<usize>) {
        self.it = it;
    }

    /// What `it` names here: None outside a predicate, Some(Unknown)
    /// inside one over elements this cannot type.
    pub fn it(&self) -> Option<&Ty> {
        self.it.map(|i| &self.its[i].0)
    }

    pub(super) fn bind(&mut self, name: &'a str, ty: Ty) {
        self.bind_as(name, ty, false, None);
    }

    /// Binds `name` to ROM data of type `ty`.
    pub(super) fn bind_rom(&mut self, name: &'a str, ty: Ty) {
        self.bind_as(name, ty, true, None);
    }

    /// Binds `name` to an actor of parameter `origin` ([`Scope::origin`]),
    /// if it names one.
    pub(super) fn bind_from(&mut self, name: &'a str, ty: Ty, origin: Option<&'a str>) {
        self.bind_as(name, ty, false, origin);
    }

    fn bind_as(&mut self, name: &'a str, ty: Ty, rom: bool, origin: Option<&'a str>) {
        let (start, end) = self.at;
        self.origins
            .entry(name)
            .or_default()
            .add(Binding { start, end, origin });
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

/// One binding of a local: the byte range of its scope, from the binder
/// on, and the parameter whose actor it names, if any.
#[derive(Clone, Copy)]
struct Binding<'a> {
    start: usize,
    end: usize,
    origin: Option<&'a str>,
}

/// The bindings of one local name, ordered by where each starts.
#[derive(Default)]
struct Origins<'a> {
    bindings: Vec<Binding<'a>>,
    /// The origin every binding shares, if they all share one.
    agreed: Option<Option<&'a str>>,
}

impl<'a> Origins<'a> {
    fn add(&mut self, b: Binding<'a>) {
        self.agreed = match self.agreed {
            None if self.bindings.is_empty() => Some(b.origin),
            Some(o) if o == b.origin => Some(o),
            _ => None,
        };
        let k = self.bindings.partition_point(|x| x.start <= b.start);
        self.bindings.insert(k, b);
    }

    /// The origin of the binding a use at byte `at` names: the one that
    /// starts last at or before it among those whose scope holds it. A
    /// name means one thing in one body (D-SHADOWS-LOCAL), so only
    /// sibling scopes bind one name twice, and the binding found is the
    /// last one starting before the use but where shadowing is refused.
    fn at(&self, at: usize) -> Option<&'a str> {
        if let Some(o) = self.agreed {
            return o;
        }
        let k = self.bindings.partition_point(|x| x.start <= at);
        self.bindings[..k]
            .iter()
            .rev()
            .find(|b| at < b.end)
            .and_then(|b| b.origin)
    }
}

/// Whether a parameter of type `ty` passes an identity: an actor reference
/// or a pool (`pool G` is typed as an array of unknown length of its kind
/// or protocol; pool_param.rs).
pub(super) fn passes_identity(ty: &Ty) -> bool {
    match ty {
        Ty::Array(e, None) => e.is_actor_ref(),
        t => t.is_actor_ref(),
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
