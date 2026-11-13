//! Places: what an assignment writes and an `inout` argument aliases, from
//! a written place through the checker's resolution of its base.

use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{Place, PlaceSeg};

use crate::error::{DebugCheck, OPTIONAL_CHAIN, R, Unsupported};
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
}

/// One step into a stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    X,
    Y,
    Index(i64),
}

/// A resolved place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRef {
    pub root: Root,
    pub path: Vec<Seg>,
}

fn step<'v>(v: &'v mut Val, seg: Seg, at: &str) -> R<&'v mut Val> {
    match (v, seg) {
        (Val::Array(items), Seg::Index(i)) => {
            let len = items.len();
            usize::try_from(i)
                .ok()
                .and_then(|i| items.get_mut(i))
                .ok_or(DebugCheck::Bounds { index: i, len }.into())
        }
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

    /// The single actor of kind `kind` (`Paddle.pos`), if one is reserved
    /// or live.
    pub fn single(&self, kind: &str, at: &str) -> R<ActorRef> {
        let k = self
            .model
            .kind(kind)
            .ok_or_else(|| Unsupported::new("a kind", at))?;
        let g = self
            .model
            .group(k, None)
            .expect("every kind has a single group");
        match self.world.groups[g].slots[0] {
            Some(_) => Ok(self.world.reference(g, 0)),
            None => Err(DebugCheck::DeadActor.into()),
        }
    }

    /// The root a bare name resolves to, through the checker's resolution
    /// `res`; None for a name that is not a stored place.
    pub fn name_root(
        &self,
        name: &str,
        res: Option<&Resolution>,
        env: &Env<'a>,
        base: usize,
    ) -> R<Option<PlaceRef>> {
        let root = match res {
            Some(Resolution::Local | Resolution::Param) => {
                let i = env.find(name, base).ok_or_else(|| {
                    Unsupported::new("a local the interpreter did not bind", name)
                })?;
                if let Val::Ref(p) = &env.slots[i].1 {
                    return Ok(Some((**p).clone()));
                }
                Root::Local(i)
            }
            Some(Resolution::OwnerField | Resolution::ActorField) => {
                let def = self.owner_def(self.owner);
                let i = def
                    .field(name)
                    .ok_or_else(|| Unsupported::new("an owner field", name))?;
                Root::Field(self.owner, i)
            }
            Some(Resolution::Item(Def::Var)) => Root::Var(
                self.model
                    .var(name)
                    .ok_or_else(|| Unsupported::new("a var", name))?,
            ),
            _ => return Ok(None),
        };
        Ok(Some(PlaceRef {
            root,
            path: Vec::new(),
        }))
    }

    /// The place a written place names.
    pub fn place(&mut self, p: Place<'a>, env: &mut Env<'a>, base: usize) -> R<PlaceRef> {
        let at = p.0.text();
        if p.is_chained() {
            return Err(Unsupported::new(OPTIONAL_CHAIN, at).into());
        }
        let name = p.base().map(|n| n.text).unwrap_or("");
        let res = self.res(p.0).cloned();
        let mut segs = p.segments().into_iter().peekable();
        let mut place = match self.name_root(name, res.as_ref(), env, base)? {
            Some(place) => place,
            None => match res {
                Some(Resolution::Item(Def::Kind)) => {
                    let r = self.single(name, at)?;
                    let Some(PlaceSeg::Field(f)) = segs.next() else {
                        return Err(Unsupported::new("a kind used as a place", at).into());
                    };
                    PlaceRef {
                        root: self.actor_field(r, f.text, at)?,
                        path: Vec::new(),
                    }
                }
                _ => {
                    return Err(Unsupported::new("a place the interpreter cannot write", at).into());
                }
            },
        };
        for seg in segs {
            match seg {
                PlaceSeg::Field(f) => match (self.read(&place, env, at)?, f.text) {
                    (Val::Actor(Some(r)), field) => {
                        place = PlaceRef {
                            root: self.actor_field(r, field, at)?,
                            path: Vec::new(),
                        };
                    }
                    (Val::Actor(None), _) => return Err(DebugCheck::DeadActor.into()),
                    (Val::Vec2(..), "x") => place.path.push(Seg::X),
                    (Val::Vec2(..), "y") => place.path.push(Seg::Y),
                    _ => {
                        return Err(
                            Unsupported::new("a field of a record (not built yet)", at).into()
                        );
                    }
                },
                PlaceSeg::Index(e) => {
                    let i = self.eval(e, env, base)?.int(at)?;
                    place.path.push(Seg::Index(i));
                }
                PlaceSeg::OptField(_) => return Err(Unsupported::new(OPTIONAL_CHAIN, at).into()),
            }
        }
        Ok(place)
    }

    /// The place a typed place names: an `&p` argument of a typed call.
    pub fn typed_place(
        &mut self,
        p: &'a ldh_ir::ast::Place,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<PlaceRef> {
        use ldh_ir::ast::{PlaceBase as B, PlaceSeg as S, Type};
        let at = self.text(&p.origin);
        let mut place = match &p.base {
            B::Name(n) => self
                .name_place(*n, env, base, at)?
                .ok_or_else(|| Unsupported::new("a place the interpreter cannot write", at))?,
            B::ActorField { actor, field } => {
                let r = match self.value(actor, env, base)? {
                    Val::Actor(Some(r)) => r,
                    Val::Actor(None) => return Err(DebugCheck::DeadActor.into()),
                    _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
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
                S::Field { .. } => {
                    return Err(Unsupported::new("a field of a record (not built yet)", at).into());
                }
                S::Index { index, .. } => {
                    let i = self.value(index, env, base)?.int(at)?;
                    place.path.push(Seg::Index(i));
                }
            }
        }
        Ok(place)
    }

    fn root_mut<'e>(&'e mut self, root: Root, env: &'e mut Env<'a>) -> R<&'e mut Val> {
        // A `var` or field read while the declarations are still starting
        // (an initializer naming a later `var`, a default naming a field)
        // has no value yet.
        let unset = || Unsupported::new("a value read before it is initialized", "").into();
        match root {
            Root::Var(i) => self.world.vars.get_mut(i).ok_or_else(unset),
            Root::Local(i) => Ok(&mut env.slots[i].1),
            Root::Field(owner, i) => match self.world.owner_mut(owner) {
                Some(o) => o.fields.get_mut(i).ok_or_else(unset),
                None => Err(DebugCheck::DeadActor.into()),
            },
        }
    }

    /// The value a place holds.
    pub fn read(&mut self, p: &PlaceRef, env: &mut Env<'a>, at: &str) -> R<Val> {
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

    /// Stores `value` at a place, converted to the place's type.
    pub fn write(&mut self, p: &PlaceRef, value: Val, env: &mut Env<'a>, at: &str) -> R<()> {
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
