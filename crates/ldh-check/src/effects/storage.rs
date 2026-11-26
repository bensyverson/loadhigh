//! Where what a body reads and writes lives: the one spelling of each
//! place (facts.rs ▸ Target), however the source names it.
//!
//! A path (a written place, a field read, a template hole; paths.rs)
//! starts at a base and steps through fields and elements. The storage it reaches is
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
use ldh_syntax::ast::Node;

use super::facts::{Device, Target};
use super::paths::actor_field;
use super::scope::Scope;
use crate::builtins;
use crate::program::{NodeKey, Resolution};
use crate::symbols::Def;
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

pub(super) const ACTORS: Storage = Storage::Target(Target::Device(Device::Actors));

impl Scope<'_, '_> {
    pub fn resolution(&self, n: Node<'_>) -> Option<&Resolution> {
        self.program.resolutions.get(&NodeKey::of(self.file, n))
    }

    /// The owner whose bare fields the body names.
    pub(super) fn owner(&self) -> Option<&str> {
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
            // An embedded std module without a `var` holds no state: its
            // members are constants, types and callables.
            Some(Resolution::Item(Def::Module))
                if self
                    .program
                    .symbols
                    .std_module(name)
                    .is_some_and(|m| !m.has_state) =>
            {
                None
            }
            Some(Resolution::Item(def)) => def_read(*def, name),
            // An any/all predicate's element is bound by the walk, not
            // state: reading it reads nothing; its fields are field reads.
            Some(Resolution::Builtin) | None if name == "it" && self.it().is_some() => None,
            Some(Resolution::Builtin) | None => builtin_read(name),
        }
    }

    /// A parameter as a base: an `inout` one is the caller's storage, and
    /// any other is read here as a local of the body. A by-value argument
    /// is not copied (rulings ▸ Twenty-eighth round 8), but nothing writes
    /// it during the call: the body may not (D-PARAM-READONLY), and a call
    /// passing a place its callee writes is refused (by_value.rs), so the
    /// caller's place and a copy read the same.
    pub(super) fn param_root(&self, name: &str) -> Storage {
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
                // A part of a sprite, or its `pending` (04 §7 ▸ Sprite parts).
                Some(Resolution::Item(Def::Asset(AssetKind::Sprite)))
                    if self.program.symbols.sprite_member(name, field).is_some() =>
                {
                    return vec![Storage::Target(Target::Field {
                        owner: name.to_owned(),
                        field: field.to_owned(),
                    })];
                }
                // A canvas's `pending`, read by its name (a side is a
                // constant).
                Some(Resolution::Item(Def::Asset(AssetKind::Canvas))) => {
                    return canvas_pending(field);
                }
                // A constant's member, or a name whose own read already says
                // what this reads (a module's: Unknown).
                Some(Resolution::Item(d)) if !matches!(d, Def::Kind | Def::Var) => {
                    return Vec::new();
                }
                Some(Resolution::Builtin) | None if name != "self" && name != "it" => {
                    return Vec::new();
                }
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
            Ty::Asset(AssetKind::Map) | Ty::Map(_) => {
                vec![Storage::Target(Target::Device(Device::Background))]
            }
            // A handle's `pending` reads whichever canvas it holds.
            Ty::Asset(AssetKind::Canvas) => canvas_pending(field),
            _ => Vec::new(),
        }
    }

    /// The type of name expression `n` from what it resolves to, where the
    /// checker records none for it (a single kind, a var, as a field's
    /// base); Unknown for anything else.
    pub(super) fn name_ty(&self, n: Node<'_>) -> Ty {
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
            Some(Resolution::Builtin) | None => match (name, self.actor, self.it()) {
                ("self", Some(a), _) => Ty::Kind(a.to_owned()),
                ("it", _, Some(t)) => t.clone(),
                _ => Ty::Unknown,
            },
            Some(Resolution::Item(_)) => Ty::Unknown,
        }
    }

    /// Whether expression `n` is ROM data: a table, const or asset, an
    /// element or field of one, or a `let` bound only to such data.
    pub(super) fn in_rom(&self, n: Node<'_>) -> bool {
        let mut n = n;
        while matches!(
            n.kind(),
            NodeKind::IndexExpr
                | NodeKind::FieldExpr
                | NodeKind::OptFieldExpr
                | NodeKind::ParenExpr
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
            || matches!(self.resolution(n), Some(Resolution::Local)) && self.rom_local(n.text())
    }
}

/// What canvas field `field` reads: the dirty bits for `pending`, nothing
/// for a side, which is a constant (03 ▸ A canvas).
fn canvas_pending(field: &str) -> Vec<Storage> {
    if field == "pending" {
        vec![Storage::Target(Target::Device(Device::Canvas))]
    } else {
        Vec::new()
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
        Def::Rng | Def::Raster | Def::Event | Def::Module | Def::Imported => Some(Storage::Unknown),
    }
}

/// What reading a built-in value reads (builtins.rs ▸ value); None for
/// one no statement changes within a tick.
pub(crate) fn builtin_read(name: &str) -> Option<Storage> {
    match name {
        // The input sample and the tick count are fixed for the tick
        // (04 ▸ 3); a band's line for the band; `self` is the body's own
        // reference; `none` a literal; `loading` changes only as the
        // queue drains, between ticks (04 §7 ▸ Tile data under `seamless`).
        "ticks" | "held" | "pressed" | "released" | "line" | "self" | "none" | "loading" => None,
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
