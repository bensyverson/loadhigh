//! Paths through storage (storage.rs ▸ the module's rules): a written
//! place, a field read or a template hole starts at a base and steps
//! through fields and elements; each step from an actor reference reaches
//! the actor's field, and a field step from a value of unknown type ends
//! the path in Unknown.

use ldh_syntax::ast::{Place, PlaceSeg};

use super::facts::{Device, Target};
use super::scope::Scope;
use super::storage::{ACTORS, Storage, builtin_read};
use crate::builtins;
use crate::program::Resolution;
use crate::symbols::{Def, FieldSig};
use crate::ty::{AssetKind, Ty};

/// One step of a path.
#[derive(Clone, Copy)]
pub(crate) enum Step<'s> {
    Field(&'s str),
    Index,
}

impl Scope<'_, '_> {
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
                // A write through a chain is a write (the optional-chaining
                // design ▸ P12).
                PlaceSeg::Field(f) | PlaceSeg::OptField(f) => Step::Field(f.text),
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
        self.typed_path(res, base, steps).0
    }

    /// [`Scope::path`], with the type of the value the path reaches
    /// (Unknown where the declarations do not say).
    pub fn typed_path(
        &self,
        res: Option<&Resolution>,
        base: &str,
        steps: &[Step<'_>],
    ) -> (Vec<Storage>, Ty) {
        let syms = &self.program.symbols;
        let field_of = |owner: &str, field: &str| {
            Storage::Target(Target::Field {
                owner: owner.to_owned(),
                field: field.to_owned(),
            })
        };
        let unknown = || (vec![Storage::Unknown], Ty::Unknown);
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
                    let ty = syms.pools.get(base).map_or(Ty::Unknown, |p| {
                        Ty::Array(Box::new(Ty::Kind(p.kind.to_owned())), None)
                    });
                    (Some(ACTORS), ty, steps)
                }
                Def::Protocol => {
                    let ty = Ty::Array(Box::new(Ty::Protocol(base.into())), None);
                    (Some(ACTORS), ty, steps)
                }
                // A part, or a parted sprite's `pending`: a field of the
                // sprite, `lead.hat` (04 §7 ▸ Sprite parts).
                Def::Asset(AssetKind::Sprite)
                    if matches!(steps.first(), Some(Step::Field(f))
                        if syms.sprite_member(base, f).is_some()) =>
                {
                    let Some((Step::Field(f), rest)) = steps.split_first() else {
                        return unknown();
                    };
                    let ty = syms.sprite_member(base, f).unwrap_or(Ty::Unknown);
                    (Some(field_of(base, f)), ty, rest)
                }
                Def::Const | Def::Table | Def::Asset(_) | Def::Enum | Def::Record => {
                    // Constants: read, never written (D-ROM-WRITE and
                    // D-LET-REASSIGNED refuse a write).
                    return (Vec::new(), Ty::Unknown);
                }
                Def::Fn
                | Def::Proc
                | Def::Task
                | Def::Union
                | Def::Rng
                | Def::Raster
                | Def::Event
                | Def::Module
                | Def::Imported => return unknown(),
            },
            // `self` and `camera` as a place's base resolve as built-ins
            // (write.rs ▸ place); `it`, and a field read or hole's base,
            // may have no resolution.
            Some(Resolution::Builtin) | None => match (base, self.actor, self.it()) {
                ("self", Some(a), _) => (None, Ty::Kind(a.into()), steps),
                ("camera", _, _) => (
                    Some(Storage::Target(Target::Device(Device::Camera))),
                    Ty::V2,
                    steps,
                ),
                // An any/all predicate's element: a binder of the walk.
                ("it", _, Some(t)) => (None, t.clone(), steps),
                _ => {
                    // A device's member the design types, `bg.pal`, is the
                    // device's own state (04 §7 ▸ The background's palette).
                    if let [Step::Field(f)] = steps
                        && let Some(ty) = builtins::member(base, f)
                        && let Some(device) = builtin_read(base)
                    {
                        return (vec![device], ty);
                    }
                    match builtin_read(base) {
                        None if steps.is_empty() => return (Vec::new(), Ty::Unknown),
                        _ => return unknown(),
                    }
                }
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
                        return (out, Ty::Unknown);
                    }
                    ty = self.member(&ty, f);
                }
                Step::Index => {
                    ty = match ty {
                        Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                        t if t.is_actor_ref() => {
                            out.push(Storage::Unknown);
                            return (out, Ty::Unknown);
                        }
                        _ => Ty::Unknown,
                    };
                }
            }
        }
        if out.is_empty() {
            out.push(Storage::Unknown);
        }
        (out, ty)
    }

    /// The type of field `f` of owner `owner`, an actor kind or a scene.
    pub(super) fn owner_field(&self, owner: &str, f: &str) -> Ty {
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
pub(super) fn actor_field(ty: &Ty, f: &str) -> Option<Target> {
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
