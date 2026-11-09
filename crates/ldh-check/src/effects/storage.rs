//! Where what a body reads and writes lives: the one spelling of each
//! place (facts.rs ▸ Target), however the source names it.
//!
//! A path (a written place, a field read, a template hole) starts at a
//! base and steps through fields and elements. The storage it reaches is
//! the base's, unless a step dereferences an actor reference: a field of a
//! value of type `K` (or `K?`) is `Field { K, field }`, and of a protocol
//! `P`, `ProtocolField { P, field }`. Two paths reach one place only
//! through an actor reference, an `inout` parameter (`Param`, mapped at
//! each call to the place passed), or an owner's field named bare and as
//! `Owner.field`, and each of those has one spelling here.
//!
//! A field step from a value whose type is Unknown may dereference a
//! reference the checker cannot see, so the path ends in
//! [`Storage::Unknown`], and the caller marks the body's facts incomplete.
//! Each classification matches its input exhaustively, so a new
//! resolution or declaration kind is not read as "no effect" by default.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Node, Place, PlaceSeg};

use super::facts::{Device, Target};
use super::scope::Scope;
use crate::builtins;
use crate::program::{NodeKey, Resolution};
use crate::symbols::{Def, FieldSig};
use crate::ty::{AssetKind, Ty};

/// Where a read or a write lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Storage {
    /// A place beyond the body's locals.
    Target(Target),
    /// A local of the body, or a by-value parameter, by name: only the
    /// body sees it, and a callee writes it only through `&name`.
    Local(String),
    /// A place the checker cannot name.
    Unknown,
}

const ACTORS: Storage = Storage::Target(Target::Device(Device::Actors));

/// One step of a path.
#[derive(Clone, Copy)]
pub(crate) enum Step<'s> {
    Field(&'s str),
    Index,
}

impl Scope<'_, '_> {
    pub fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program.resolutions.get(&NodeKey::of(self.file, n))
    }

    /// The owner whose bare fields the body names.
    fn owner(&self) -> Option<&str> {
        self.actor.or(self.scene)
    }

    /// What reading bare name `name`, resolved as `res`, reads; None for
    /// a constant.
    pub fn name_read(&self, res: Option<&Resolution>, name: &str) -> Option<Storage> {
        let field = |owner: Option<&str>| {
            owner.map_or(Storage::Unknown, |o| {
                Storage::Target(Target::Field {
                    owner: o.to_owned(),
                    field: name.to_owned(),
                })
            })
        };
        match res {
            Some(Resolution::Local) => Some(Storage::Local(name.to_owned())),
            Some(Resolution::Param) => Some(self.param_root(name)),
            Some(Resolution::OwnerField) => Some(field(self.owner())),
            Some(Resolution::ActorField) => Some(field(self.actor)),
            Some(Resolution::Item(def)) => def_read(*def, name),
            Some(Resolution::Builtin) | None => builtin_read(name),
        }
    }

    /// A parameter as a base: an `inout` one is the caller's storage, and
    /// any other a copy the body owns (the S2 interpreter copies a
    /// by-value argument).
    fn param_root(&self, name: &str) -> Storage {
        match self.param(name) {
            Some((_, true)) => Storage::Target(Target::Param(name.to_owned())),
            Some((_, false)) => Storage::Local(name.to_owned()),
            None => Storage::Unknown,
        }
    }

    /// What field expression `n` (`base.field`) reads beyond what its base
    /// expression reads: the field of the actor or scene it reaches.
    pub fn field_read(&self, n: Node<'_>) -> Vec<Storage> {
        let (Some(base), Some(field)) = (n.children().next(), n.words().next()) else {
            return vec![Storage::Unknown];
        };
        let field = field.text;
        if base.kind() == NodeKind::NameRef {
            let name = base.words().next().map_or("", |w| w.text);
            match self.resolution(base) {
                Some(Resolution::Item(Def::Scene)) => {
                    return vec![Storage::Target(Target::Field {
                        owner: name.to_owned(),
                        field: field.to_owned(),
                    })];
                }
                // A constant's member, or a name whose own read already says
                // what this reads (a module's: Unknown).
                Some(Resolution::Item(d)) if !matches!(d, Def::Kind | Def::Var) => {
                    return Vec::new();
                }
                Some(Resolution::Builtin) | None if name != "self" => return Vec::new(),
                _ => {}
            }
        }
        let ty = match self.ty(base) {
            Ty::Unknown => self.name_ty(base),
            t => t,
        };
        if let Some(t) = actor_field(&ty, field) {
            let mut out = vec![Storage::Target(t)];
            if field == "alive" {
                out.push(ACTORS);
            }
            return out;
        }
        match ty {
            // A built-in's result is a value, never a reference, and ROM
            // data (a table, a const, an asset) holds none.
            Ty::Unknown if !is_builtin_call(base) && !self.in_rom(base) => vec![Storage::Unknown],
            Ty::Asset(AssetKind::Map) => vec![Storage::Target(Target::Device(Device::Background))],
            _ => Vec::new(),
        }
    }

    /// The type of name expression `n` from what it resolves to, where the
    /// checker records none for it (a single kind, a var, as a field's
    /// base); Unknown for anything else.
    fn name_ty(&self, n: Node<'_>) -> Ty {
        if n.kind() != NodeKind::NameRef {
            return Ty::Unknown;
        }
        let name = n.words().next().map_or("", |w| w.text);
        let syms = &self.program.symbols;
        match self.resolution(n) {
            Some(Resolution::Item(Def::Kind)) => Ty::Kind(name.to_owned()),
            Some(Resolution::Item(Def::Var)) => syms.global(name).cloned().unwrap_or(Ty::Unknown),
            Some(Resolution::Param) => self.param(name).map_or(Ty::Unknown, |(t, _)| t.clone()),
            Some(Resolution::Local) => self.local(name),
            Some(Resolution::OwnerField) => self
                .owner()
                .map_or(Ty::Unknown, |o| self.owner_field(o, name)),
            Some(Resolution::ActorField) => builtins::actor_field(name).unwrap_or(Ty::Unknown),
            Some(Resolution::Builtin) | None => match (name, self.actor) {
                ("self", Some(a)) => Ty::Kind(a.to_owned()),
                _ => Ty::Unknown,
            },
            Some(Resolution::Item(_)) => Ty::Unknown,
        }
    }

    /// Whether expression `n` is ROM data: a table, const or asset, or an
    /// element or field of one.
    fn in_rom(&self, n: Node<'_>) -> bool {
        let mut n = n;
        while matches!(
            n.kind(),
            NodeKind::IndexExpr | NodeKind::FieldExpr | NodeKind::ParenExpr
        ) {
            let Some(first) = n.children().next() else {
                return false;
            };
            n = first;
        }
        n.kind() == NodeKind::NameRef
            && matches!(
                self.resolution(n),
                Some(Resolution::Item(
                    Def::Table | Def::Const | Def::Asset(_) | Def::Enum
                ))
            )
    }

    /// Written place `p`: where the write lands, and what is read to find
    /// it (each reference the place goes through), in evaluation order.
    pub fn place(&self, p: Place<'_>) -> (Storage, Vec<Storage>) {
        let Some(base) = p.base() else {
            return (Storage::Unknown, Vec::new());
        };
        let steps: Vec<Step<'_>> = p
            .segments()
            .iter()
            .map(|s| match s {
                PlaceSeg::Field(f) => Step::Field(f.text),
                PlaceSeg::Index(_) => Step::Index,
            })
            .collect();
        let mut all = self.path(self.resolution(p.0), base.text, &steps);
        let to = all.pop().unwrap_or(Storage::Unknown);
        (to, all)
    }

    /// Every storage the path `base` then `steps` passes through: the
    /// base's, then each actor field it dereferences, the last being where
    /// it lands; ending in Unknown where that cannot be told.
    pub fn path(&self, res: Option<&Resolution>, base: &str, steps: &[Step<'_>]) -> Vec<Storage> {
        let syms = &self.program.symbols;
        let field_of = |owner: &str, field: &str| {
            Storage::Target(Target::Field {
                owner: owner.to_owned(),
                field: field.to_owned(),
            })
        };
        let unknown = || vec![Storage::Unknown];
        // The base's storage (None for a reference with none of its own)
        // and type, and the steps after it.
        let (root, ty, rest): (Option<Storage>, Ty, &[Step<'_>]) = match res {
            Some(Resolution::Local) => (Some(Storage::Local(base.into())), self.local(base), steps),
            Some(Resolution::Param) => {
                let ty = self.param(base).map_or(Ty::Unknown, |(t, _)| t.clone());
                (Some(self.param_root(base)), ty, steps)
            }
            Some(Resolution::OwnerField) => match self.owner() {
                Some(o) => (Some(field_of(o, base)), self.owner_field(o, base), steps),
                None => return unknown(),
            },
            Some(Resolution::ActorField) => match self.actor {
                Some(a) => {
                    let ty = builtins::actor_field(base).unwrap_or(Ty::Unknown);
                    (Some(field_of(a, base)), ty, steps)
                }
                None => return unknown(),
            },
            Some(Resolution::Item(def)) => match def {
                Def::Var => {
                    let ty = syms.global(base).cloned().unwrap_or(Ty::Unknown);
                    (
                        Some(Storage::Target(Target::Global(base.into()))),
                        ty,
                        steps,
                    )
                }
                Def::Scene => {
                    let Some((Step::Field(f), rest)) = steps.split_first() else {
                        return unknown();
                    };
                    (Some(field_of(base, f)), self.owner_field(base, f), rest)
                }
                // A single kind is a reference: its first step reaches it.
                Def::Kind => (Some(ACTORS), Ty::Kind(base.into()), steps),
                Def::Pool => {
                    let ty = syms.pools.get(base).map_or(Ty::Unknown, |k| {
                        Ty::Array(Box::new(Ty::Kind((*k).to_owned())), 0)
                    });
                    (Some(ACTORS), ty, steps)
                }
                Def::Protocol => {
                    let ty = Ty::Array(Box::new(Ty::Protocol(base.into())), 0);
                    (Some(ACTORS), ty, steps)
                }
                Def::Const | Def::Table | Def::Asset(_) | Def::Enum | Def::Record => {
                    // Constants: read, never written (D-ROM-WRITE and
                    // D-LET-REASSIGNED refuse a write).
                    return Vec::new();
                }
                Def::Fn
                | Def::Proc
                | Def::Task
                | Def::Union
                | Def::Rng
                | Def::Raster
                | Def::Module
                | Def::Imported => return unknown(),
            },
            // The checker records no resolution for `self` or `camera` as a
            // place's base (write.rs ▸ place).
            Some(Resolution::Builtin) | None => match (base, self.actor) {
                ("self", Some(a)) => (None, Ty::Kind(a.into()), steps),
                ("camera", _) => (
                    Some(Storage::Target(Target::Device(Device::Camera))),
                    Ty::V2,
                    steps,
                ),
                _ => match builtin_read(base) {
                    None if steps.is_empty() => return Vec::new(),
                    _ => return unknown(),
                },
            },
        };
        let mut out: Vec<Storage> = root.into_iter().collect();
        let mut ty = ty;
        for step in rest {
            match step {
                Step::Field(f) => {
                    if let Some(t) = actor_field(&ty, f) {
                        out.push(Storage::Target(t));
                    } else if !ty.is_known() {
                        out.push(Storage::Unknown);
                        return out;
                    }
                    ty = self.member(&ty, f);
                }
                Step::Index => {
                    ty = match ty {
                        Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                        t if t.is_actor_ref() => {
                            out.push(Storage::Unknown);
                            return out;
                        }
                        _ => Ty::Unknown,
                    };
                }
            }
        }
        if out.is_empty() {
            out.push(Storage::Unknown);
        }
        out
    }

    /// The type of field `f` of owner `owner`, an actor kind or a scene.
    fn owner_field(&self, owner: &str, f: &str) -> Ty {
        let syms = &self.program.symbols;
        match syms.def(owner) {
            Some(Def::Kind) => self.member(&Ty::Kind(owner.to_owned()), f),
            Some(Def::Scene) => find(syms.scenes.get(owner), f).unwrap_or(Ty::Unknown),
            _ => Ty::Unknown,
        }
    }

    /// The type of field `f` of a value of type `ty`, Unknown where the
    /// declarations do not say.
    fn member(&self, ty: &Ty, f: &str) -> Ty {
        let syms = &self.program.symbols;
        let found = match ty {
            Ty::Record(r) => find(syms.records.get(r.as_str()), f),
            Ty::Kind(k) => find(syms.kinds.get(k.as_str()).map(|s| &s.fields), f)
                .or_else(|| builtins::actor_field(f)),
            Ty::Protocol(p) => {
                find(syms.protocols.get(p.as_str()), f).or_else(|| builtins::actor_field(f))
            }
            Ty::Optional(t) => return self.member(t, f),
            Ty::V2 if matches!(f, "x" | "y") => Some(Ty::Px),
            Ty::Vel2 if matches!(f, "x" | "y") => Some(Ty::Fx),
            _ => None,
        };
        found.unwrap_or(Ty::Unknown)
    }
}

/// Field `f`'s declared type among `fields`.
fn find(fields: Option<&Vec<FieldSig<'_>>>, f: &str) -> Option<Ty> {
    fields
        .and_then(|fs| fs.iter().find(|x| x.name == f))
        .map(|x| x.ty.clone())
}

/// The field `f` of the actor a value of type `ty` refers to, if it is a
/// reference.
fn actor_field(ty: &Ty, f: &str) -> Option<Target> {
    match ty {
        Ty::Kind(k) => Some(Target::Field {
            owner: k.clone(),
            field: f.to_owned(),
        }),
        Ty::Protocol(p) => Some(Target::ProtocolField {
            protocol: p.clone(),
            field: f.to_owned(),
        }),
        Ty::Optional(t) => actor_field(t, f),
        _ => None,
    }
}

/// What reading a declaration's name reads; None for a constant.
fn def_read(def: Def, name: &str) -> Option<Storage> {
    match def {
        Def::Var => Some(Storage::Target(Target::Global(name.to_owned()))),
        // Which actors are live, and in which slots.
        Def::Kind | Def::Pool | Def::Protocol => Some(ACTORS),
        // A scene's fields are read through `Play.hits` (field_read).
        Def::Const
        | Def::Fn
        | Def::Proc
        | Def::Task
        | Def::Record
        | Def::Union
        | Def::Enum
        | Def::Scene
        | Def::Table
        | Def::Asset(_) => None,
        Def::Rng | Def::Raster | Def::Module | Def::Imported => Some(Storage::Unknown),
    }
}

/// What reading a built-in value reads (builtins.rs ▸ value); None for
/// one no statement changes within a tick.
pub(crate) fn builtin_read(name: &str) -> Option<Storage> {
    match name {
        // The input sample and the tick count are fixed for the tick
        // (04 ▸ 3); a band's line for the band; `self` is the body's own
        // reference; `none` a literal.
        "ticks" | "held" | "pressed" | "released" | "line" | "self" | "none" => None,
        "camera" => Some(Storage::Target(Target::Device(Device::Camera))),
        "bg" => Some(Storage::Target(Target::Device(Device::Background))),
        _ => Some(Storage::Unknown),
    }
}

/// Whether `n` is a call of a built-in callable.
fn is_builtin_call(n: Node<'_>) -> bool {
    n.kind() == NodeKind::CallExpr
        && n.children()
            .next()
            .and_then(|c| c.words().next())
            .is_some_and(|w| builtins::CALLABLES.contains(&w.text))
}
