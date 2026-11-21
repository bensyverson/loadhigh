//! Places: what an assignment writes and an `inout` argument aliases, from
//! a typed place, its base a resolved name (design part 12 ▸ The typed
//! AST).

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::memory::OwnerId;
use crate::trail::Env;
use crate::value::{ActorRef, Val, store_like};

/// Where a place's value is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    Var(usize),
    Field(OwnerId, usize),
    /// A local or parameter, by its index in the trail's locals.
    Local(usize),
    /// `camera` (view.rs).
    Camera,
    /// `bg.pal`, which is written and not read (frame.rs).
    BgPal,
    /// A sprite's part, `lead.hat`: its asset index and the part's
    /// (parts.rs).
    Part(usize, u16),
}

/// One step into a stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    X,
    Y,
    Index(i64),
    /// A record's field, by its position.
    Field(usize),
}

/// A resolved place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRef {
    pub root: Root,
    pub path: Vec<Seg>,
}

fn step<'v>(v: &'v mut Val, seg: Seg, at: &str) -> R<&'v mut Val> {
    match (v, seg) {
        // A ring's item 0 is its oldest (rulings ▸ Ninety-second round 8).
        (Val::Array(items) | Val::Ring(items), Seg::Index(i)) => {
            let len = items.len();
            usize::try_from(i)
                .ok()
                .and_then(|i| items.get_mut(i))
                .ok_or(DebugCheck::Bounds { index: i, len }.into())
        }
        (Val::Record(fields), Seg::Field(i)) => fields
            .get_mut(i)
            .ok_or_else(|| Unsupported::new(crate::value::MISTYPED, at).into()),
        _ => Err(Unsupported::new("a step into a value that has none", at).into()),
    }
}

impl<'a> Exec<'_, 'a> {
    /// The field `name` of the actor `r` names, as a root.
    pub fn actor_field(&self, r: ActorRef, name: &str, at: &str) -> R<Root> {
        if self.world.resolve(r)?.is_none() {
            return Err(DebugCheck::DeadActor.into());
        }
        let kind = self.model.groups[r.group].kind;
        let i = self.model.kinds[kind]
            .field(name)
            .ok_or_else(|| Unsupported::new("an actor field", at))?;
        Ok(Root::Field(r.into(), i))
    }

    /// The single actor of kind `k` (`Paddle.pos`), if one is reserved or
    /// live.
    pub fn single(&self, k: usize) -> R<ActorRef> {
        let g = self
            .model
            .group(k, None)
            .expect("every kind has a single group");
        match self.world.groups[g].slots[0] {
            Some(_) => Ok(self.world.reference(g, 0)),
            None => Err(DebugCheck::DeadActor.into()),
        }
    }

    /// The place a typed place names: an assignment's target or an `&p`
    /// argument of a typed call.
    pub fn typed_place(
        &mut self,
        p: &'a ldh_ir::ast::Place,
        env: &mut Env,
        base: usize,
    ) -> R<PlaceRef> {
        self.typed_place_with(p, None, env, base)
    }

    /// [`Exec::typed_place`], its base's actor `given` when a chain has
    /// read it already (ring.rs), so it is not evaluated again.
    pub fn typed_place_with(
        &mut self,
        p: &'a ldh_ir::ast::Place,
        given: Option<ActorRef>,
        env: &mut Env,
        base: usize,
    ) -> R<PlaceRef> {
        use ldh_ir::ast::{PlaceBase as B, PlaceSeg as S, Type};
        let at = self.text(&p.origin);
        let mut place = match &p.base {
            B::Name(ldh_ir::ast::Name::Builtin(ldh_ir::ast::BuiltinValue::BgPal)) => PlaceRef {
                root: Root::BgPal,
                path: Vec::new(),
            },
            B::Name(n) => self
                .name_place(*n, env, base, at)?
                .ok_or_else(|| Unsupported::new("a place the interpreter cannot write", at))?,
            B::ActorField { actor, field } => {
                let r = match given {
                    Some(r) => r,
                    None => match self.value(actor, env, base)? {
                        Val::Actor(Some(r)) => r,
                        Val::Actor(None) => return Err(DebugCheck::DeadActor.into()),
                        _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
                    },
                };
                let name = self
                    .actor_field_name(&actor.ty, *field)
                    .ok_or_else(|| Unsupported::new("an actor field", at))?;
                PlaceRef {
                    root: self.actor_field(r, name, at)?,
                    path: Vec::new(),
                }
            }
        };
        for seg in &p.segs {
            match seg {
                S::Field {
                    base_ty: Type::V2 | Type::Vel2,
                    field,
                } => place.path.push(if field.0 == 0 { Seg::X } else { Seg::Y }),
                S::Field {
                    base_ty: Type::Record(_),
                    field,
                } => place.path.push(Seg::Field(field.index())),
                S::Field { .. } => {
                    return Err(Unsupported::new("a field of this type", at).into());
                }
                S::Index { index, .. } => {
                    let i = self.value(index, env, base)?.int(at)?;
                    place.path.push(Seg::Index(i));
                }
            }
        }
        Ok(place)
    }

    fn root_mut<'e>(&'e mut self, root: Root, env: &'e mut Env) -> R<&'e mut Val> {
        // A `var` or field read while the declarations are still starting
        // (an initializer naming a later `var`, a default naming a field)
        // has no value yet.
        let unset = || Unsupported::new("a value read before it is initialized", "").into();
        match root {
            Root::Var(i) => self.world.vars.get_mut(i).ok_or_else(unset),
            Root::Local(i) => Ok(&mut env.slots[i].1),
            Root::Camera => Ok(&mut self.world.camera),
            // Its value at a scene start, the identity, may be no declared
            // palette, so a read of it is not run (unruled).
            Root::BgPal => Err(Unsupported::new("a read of `bg.pal`", "").into()),
            Root::Part(a, p) => self.world.looks[a]
                .get_mut(usize::from(p))
                .ok_or_else(unset),
            Root::Field(owner, i) => match self.world.owner_mut(owner) {
                Some(o) => o.fields.get_mut(i).ok_or_else(unset),
                None => Err(DebugCheck::DeadActor.into()),
            },
        }
    }

    /// The value a place holds.
    pub fn read(&mut self, p: &PlaceRef, env: &mut Env, at: &str) -> R<Val> {
        let mut v = self.root_mut(p.root, env)?;
        for seg in &p.path {
            match (v, seg) {
                (Val::Vec2(x, _), Seg::X) => return Ok(Val::Num(*x)),
                (Val::Vec2(_, y), Seg::Y) => return Ok(Val::Num(*y)),
                (v2, s) => v = step(v2, *s, at)?,
            }
        }
        Ok(v.clone())
    }

    /// Stores `value` at a place, converted to the place's type; a compared
    /// field's store is logged when the record carries `wrote`.
    pub fn write(&mut self, p: &PlaceRef, value: Val, env: &mut Env, at: &str) -> R<()> {
        if self.anim_store(p, &value) {
            return Ok(());
        }
        if self.world.shape.lines {
            self.log_write(p, &value);
        }
        // Only a part whose variant changes has slots whose composed
        // unit changed (04 §7 ▸ Sprite parts; review rv90 F1).
        let before = match p.root {
            Root::Part(..) => Some(self.read(p, env, at)?),
            _ => None,
        };
        self.store(p, value, env, at)?;
        match p.root {
            Root::Camera => crate::view::clamp_camera(self.model, self.world, at)?,
            Root::Part(a, part) if before.as_ref() != Some(&self.read(p, env, at)?) => {
                crate::parts::assigned(self.model, self.world, a, part);
            }
            _ => {}
        }
        Ok(())
    }

    fn store(&mut self, p: &PlaceRef, value: Val, env: &mut Env, at: &str) -> R<()> {
        if p.root == Root::BgPal {
            let Val::Asset(a) = value else {
                return Err(Unsupported::new(crate::value::MISTYPED, at).into());
            };
            self.world.bg_pal = Some(a);
            return Ok(());
        }
        let mut v = self.root_mut(p.root, env)?;
        for seg in &p.path {
            match (v, seg) {
                (Val::Vec2(x, _), Seg::X) => {
                    *x = value.num(x.ty(), at)?;
                    return Ok(());
                }
                (Val::Vec2(_, y), Seg::Y) => {
                    *y = value.num(y.ty(), at)?;
                    return Ok(());
                }
                (v2, s) => v = step(v2, *s, at)?,
            }
        }
        *v = store_like(value, v, at)?;
        Ok(())
    }
}
