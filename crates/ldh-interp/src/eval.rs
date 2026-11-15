//! Expression evaluation from the typed AST (design part 12 ▸ The typed
//! AST) over ldh-tables' primitives (04 ▸ 6). Every expression carries its
//! type, every conversion is a node and every name is resolved, so nothing
//! here decides a type from a value.

use ldh_ir::ast::{self, BuiltinValue, ExprKind, Name, Origin, Type};
use ldh_tables::{Scalar, Value};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::place::{PlaceRef, Root};
use crate::trail::{Env, Key};
use crate::value::Val;

use crate::depth::{EVAL_WEIGHT, MAX_DEPTH};

/// The limit `value` stops with past `MAX_DEPTH`; out of line, off
/// `value`'s frame.
#[inline(never)]
fn too_deep(at: &str) -> Fault {
    Fault::limit(Limit::Depth, at)
}

impl<'a> Exec<'_, 'a> {
    /// The value of typed expression `e`, with `env` the trail's locals
    /// above `base`.
    ///
    /// Every arm only forwards to a helper: `value` is on every recursion
    /// through an expression, so its own frame is the budget for the
    /// checker's deepest programs (tests/it/rv22/limits.rs).
    pub fn value(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        if self.world.depth + EVAL_WEIGHT > MAX_DEPTH {
            return Err(too_deep(self.text(&e.origin)));
        }
        self.world.depth += EVAL_WEIGHT;
        let out = match &e.kind {
            ExprKind::Const(v) => Ok(Val::Num(*v)),
            ExprKind::Name(n) => self.name(*n, e, env, base),
            ExprKind::Binary { .. } => self.binary(e, env, base),
            ExprKind::Unary { op, operand } => self.unary(*op, operand, env, base),
            ExprKind::Call(c) => self.call(c, e, env, base),
            ExprKind::Field { base: b, field } => self.field(b, *field, e, env, base),
            _ => self.form(e, env, base),
        };
        self.world.depth -= EVAL_WEIGHT;
        out
    }

    pub fn need<T>(&self, x: Option<T>, at: &str) -> R<T> {
        x.ok_or_else(|| Unsupported::new("a malformed expression", at).into())
    }

    /// The source text `o` was made from, for an error's `at`.
    pub fn text(&self, o: &Origin) -> &'a str {
        crate::model::origin_text(self.model.program, o)
    }

    /// The stored place a resolved name names; None for a name that is
    /// not a stored place (a constant, a built-in value).
    pub(crate) fn name_place(
        &self,
        n: Name,
        env: &Env,
        base: usize,
        at: &str,
    ) -> R<Option<PlaceRef>> {
        let unbound = || Fault::from(Unsupported::new("a name the interpreter did not bind", at));
        let root = match n {
            Name::Local(_) | Name::Param(_) => {
                let key = match n {
                    Name::Local(s) => Key::Local(s),
                    Name::Param(p) => Key::Param(p),
                    _ => unreachable!("a local or a parameter"),
                };
                let i = env.find(key, base).ok_or_else(unbound)?;
                if let Val::Ref(p) = &env.slots[i].1 {
                    return Ok(Some((**p).clone()));
                }
                Root::Local(i)
            }
            Name::OwnerField(f) => Root::Field(self.owner, self.owner_def(self.owner).position(f)),
            // `Level.won` names the current scene's field; another scene's
            // is D-SCENE-NOT-CURRENT where the checker can tell (03 ▸
            // Naming a scene's field), and a stop here.
            Name::SceneField(s, f) if s.index() == self.world.scene_index => Root::Field(
                crate::memory::OwnerId::Scene,
                self.model.scenes[s.index()].position(f),
            ),
            Name::SceneField(..) => {
                return Err(
                    Unsupported::new("a scene's field while another scene runs", at).into(),
                );
            }
            Name::Global(g) => match self.model.var_of(g) {
                Some(v) => Root::Var(v),
                None => return Ok(None),
            },
            Name::Builtin(BuiltinValue::Camera) => Root::Camera,
            Name::Part { sprite, part } => Root::Part(sprite.index(), part),
            _ => return Ok(None),
        };
        Ok(Some(PlaceRef {
            root,
            path: Vec::new(),
        }))
    }

    fn name(&mut self, n: Name, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        let at = self.text(&e.origin);
        if let Some(p) = self.name_place(n, env, base, at)? {
            return self.read(&p, env, at);
        }
        match n {
            Name::Global(g) => self.constant(g, at),
            Name::Builtin(BuiltinValue::Ticks) => Ok(Val::Num(Value::new(
                i64::from(self.world.ticks),
                Scalar::U32,
            ))),
            Name::SelfActor => match self.owner {
                crate::memory::OwnerId::Actor { group, slot } => {
                    Ok(Val::Actor(Some(self.world.reference(group, slot))))
                }
                crate::memory::OwnerId::Scene => {
                    Err(Unsupported::new("`self` in a scene", at).into())
                }
            },
            Name::Single(k) => Ok(Val::Actor(Some(self.single(k.index())?))),
            Name::Pool(p) => self.pool_group(p, at).map(Val::Pool),
            Name::Asset(a) => Ok(Val::Asset(a)),
            Name::Builtin(BuiltinValue::Map) => self.scene_map(None, at),
            Name::Pending(a) => Ok(Val::Num(Value::bool(crate::parts::pending(
                self.world,
                a.index(),
            )))),
            Name::Builtin(BuiltinValue::Loading) => Ok(Val::Num(Value::bool(
                self.world.change.is_some_and(|c| c.loading()),
            ))),
            Name::Builtin(BuiltinValue::Line) => crate::raster::line(self.world, at),
            Name::Builtin(BuiltinValue::It) => match self.world.it.last() {
                Some(v) => Ok(v.clone()),
                None => Err(Unsupported::new("`it` outside an any or all", at).into()),
            },
            Name::Table(t) => self.table(t, at),
            Name::SceneField(..)
            | Name::Register(_)
            | Name::Protocol(_)
            | Name::Builtin(
                BuiltinValue::Tear
                | BuiltinValue::Lag
                | BuiltinValue::OamMaxPerLine
                | BuiltinValue::BgPal,
            ) => Err(Unsupported::new("a read of this name", at).into()),
            // `name_place` answers these before this match.
            Name::Local(_)
            | Name::Part { .. }
            | Name::Param(_)
            | Name::OwnerField(_)
            | Name::Builtin(BuiltinValue::Camera) => {
                Err(Unsupported::new(crate::value::MISTYPED, at).into())
            }
        }
    }

    /// `v as T` with `T` an enum: its members' count, for the range check.
    pub(crate) fn members(&self, ty: &Type) -> Option<usize> {
        match ty {
            Type::Enum(id) => Some(self.model.typed.enums[id.index()].members.len()),
            Type::Dir => Some(4),
            _ => None,
        }
    }

    /// `r.alive` (question 280): true while `r`'s actor is live and not
    /// killed this tick, as `Kind.alive` reads; false for `none`, a killed
    /// actor and a freed or reused slot (review rv25 F11).
    pub(crate) fn alive(&self, r: Option<crate::value::ActorRef>) -> R<Val> {
        let alive = match r {
            Some(r) => self.world.resolve(r)?.is_some_and(|a| a.live && !a.killed),
            None => false,
        };
        Ok(Val::Num(Value::bool(alive)))
    }

    /// The name of field `field` of a value of type `ty`, when it is an
    /// actor's: a kind's or a protocol's field.
    pub(crate) fn actor_field_name(&self, ty: &Type, field: ast::FieldIx) -> Option<&'a str> {
        let typed = self.model.typed;
        let t = match ty {
            Type::Optional(inner) => inner,
            t => t,
        };
        match t {
            Type::Kind(k) => Some(
                typed.kinds[k.index()]
                    .fields
                    .get(field.index())?
                    .decl
                    .name
                    .as_str(),
            ),
            Type::Protocol(p) => Some(
                typed.protocols[p.index()]
                    .fields
                    .get(field.index())?
                    .name
                    .as_str(),
            ),
            // Not an actor: a base the interpreter reads no field of yet.
            Type::Error
            | Type::Unit
            | Type::Scalar(_)
            | Type::V2
            | Type::Vel2
            | Type::Text
            | Type::Dir
            | Type::Choice
            | Type::TileProps
            | Type::Asset(_)
            | Type::Enum(_)
            | Type::Union(_)
            | Type::Record(_)
            | Type::Optional(_)
            | Type::Array(..)
            | Type::Ring(..)
            | Type::Pool(_)
            | Type::ProtocolPool(_)
            | Type::Tile(_)
            | Type::Map(_)
            | Type::Index(..)
            | Type::Row(..)
            | Type::Frame(_)
            | Type::Anim(_) => None,
        }
    }

    /// `b.f`: a vector's component, a record's field, or a field of the
    /// actor `b` names; none, unevaluated, when `b` is a chain that is
    /// none (chain.rs).
    fn field(
        &mut self,
        b: &'a ast::Expr,
        field: ast::FieldIx,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        let v = self.value(b, env, base)?;
        if self.chain_absent(b, &v)? {
            return Ok(crate::chain::none_of(&e.ty));
        }
        self.field_of(v, &b.ty, field, env, self.text(&e.origin))
    }

    /// Field `field` of `v`, a value of type `ty` (or of the type `ty`
    /// makes optional, a chain's present base).
    pub(crate) fn field_of(
        &mut self,
        v: Val,
        ty: &Type,
        field: ast::FieldIx,
        env: &mut Env,
        at: &str,
    ) -> R<Val> {
        let ty = match ty {
            Type::Optional(inner) => inner,
            t => t,
        };
        if let Type::V2 | Type::Vel2 = ty {
            return match (v, field.index()) {
                (Val::Vec2(x, _), 0) => Ok(Val::Num(x)),
                (Val::Vec2(_, y), 1) => Ok(Val::Num(y)),
                _ => Err(Unsupported::new(crate::value::MISTYPED, at).into()),
            };
        }
        // A row reads its row record's fields (03 ▸ Tables).
        if let Type::Row(t, _) = ty {
            let record = self.record_of_row(&v, ty, at)?;
            let of = Type::Record(self.model.typed.tables[t.index()].record);
            return self.field_of(record, &of, field, env, at);
        }
        // `props_at`'s `TileProps` is a record value too.
        if let Type::Record(_) | Type::TileProps = ty {
            return match v {
                Val::Record(mut fields) if field.index() < fields.len() => {
                    Ok(fields.swap_remove(field.index()))
                }
                _ => Err(Unsupported::new(crate::value::MISTYPED, at).into()),
            };
        }
        let name = self
            .actor_field_name(ty, field)
            .ok_or_else(|| Unsupported::new("a read of this field", at))?;
        let r = match v {
            Val::Actor(Some(r)) => r,
            Val::Actor(None) => return Err(DebugCheck::DeadActor.into()),
            _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
        };
        let root = self.actor_field(r, name, at)?;
        self.read(
            &PlaceRef {
                root,
                path: Vec::new(),
            },
            env,
            at,
        )
    }
}
