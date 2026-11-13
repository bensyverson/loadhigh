//! Expression evaluation from the typed AST (design part 12 ▸ The typed
//! AST) over ldh-tables' primitives (04 ▸ 6). Every expression carries its
//! type, every conversion is a node and every name is resolved, so nothing
//! here decides a type from a value.

use ldh_ir::ast::{self, BuiltinValue, ExprKind, Name, Origin, Type};
use ldh_syntax::ast::Expr;
use ldh_tables::{Scalar, Value};

use crate::bridge::Scope;
use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::place::{PlaceRef, Root};
use crate::trail::Env;
use crate::value::Val;

use crate::depth::{EVAL_WEIGHT, MAX_DEPTH};

/// What a CST expression with no typed counterpart stops with: the typed
/// AST holds every expression of a program `ldh check` accepts, so only a
/// form the elaborator does not build reaches this.
pub const NOT_TYPED: &str = "an expression the typed AST does not hold";

/// The limit `value` stops with past `MAX_DEPTH`; out of line, off
/// `value`'s frame.
#[inline(never)]
fn too_deep(at: &str) -> Fault {
    Fault::limit(Limit::Depth, at)
}

impl<'a> Exec<'_, 'a> {
    /// The value of the CST expression `e`: its typed AST expression's
    /// (bridge.rs), read in that expression's scope, which this leaves set
    /// (a caller in the middle of a typed expression restores its own,
    /// consts.rs). A spawn still runs from the CST (lifecycle.rs) until
    /// leaf YiU7Z2 moves the statements. Small, since every statement's
    /// expression passes through it (depth.rs).
    pub fn eval(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val> {
        match self.typed_at(e)? {
            Some(t) => self.value(t, env, base),
            None => self.spawn_at(e, env, base),
        }
    }

    /// The typed expression at `e`, its scope set; None for a spawn.
    #[inline(never)]
    fn typed_at(&mut self, mut e: Expr<'a>) -> R<Option<&'a ast::Expr>> {
        while let Expr::Paren(p) = e {
            e = self.need(p.inner(), p.0.text())?;
        }
        if let Expr::Spawn(_) = e {
            return Ok(None);
        }
        let key = crate::bridge::cst_key(self.key(e.syntax()));
        let Some((t, scope)) = self.model.index.get(&key) else {
            return Err(Unsupported::new(NOT_TYPED, e.syntax().text()).into());
        };
        self.scope = scope;
        Ok(Some(t))
    }

    /// The spawn at `e`, run from the CST.
    #[inline(never)]
    fn spawn_at(&mut self, mut e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val> {
        while let Expr::Paren(p) = e {
            e = self.need(p.inner(), p.0.text())?;
        }
        match e {
            Expr::Spawn(s) => self.spawn_expr(s, env, base),
            _ => Err(Unsupported::new(NOT_TYPED, e.syntax().text()).into()),
        }
    }

    /// The value of typed expression `e`, with `env` the trail's locals
    /// above `base`.
    ///
    /// Every arm only forwards to a helper: `value` is on every recursion
    /// through an expression, so its own frame is the budget for the
    /// checker's deepest programs (tests/it/rv22/limits.rs).
    pub fn value(&mut self, e: &'a ast::Expr, env: &mut Env<'a>, base: usize) -> R<Val> {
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
        let (start, end) = (o.span.start as usize, o.span.end as usize);
        self.model
            .program
            .files
            .get(o.file.0 as usize)
            .and_then(|f| f.source().get(start..end))
            .unwrap_or("")
    }

    /// The name a resolved local, parameter or owner field is bound by in
    /// the trail's locals or the owner's fields; None for a hidden local.
    fn bound_name(&self, n: Name) -> Option<&'a str> {
        let sc: Scope<'a> = self.scope;
        let typed = self.model.typed;
        match n {
            Name::Local(s) => sc.locals.get(s.index())?.name.as_deref(),
            Name::Param(p) => Some(sc.params.get(p.index())?.name.as_str()),
            Name::OwnerField(f) => Some(match sc.owner? {
                ast::Owner::Kind(k) => typed.kinds[k.index()]
                    .fields
                    .get(f.index())?
                    .decl
                    .name
                    .as_str(),
                ast::Owner::Scene(s) => {
                    typed.scenes[s.index()].fields.get(f.index())?.name.as_str()
                }
            }),
            Name::Global(g) => Some(typed.globals[g.index()].name.as_str()),
            Name::Single(k) => Some(typed.kinds[k.index()].name.as_str()),
            _ => None,
        }
    }

    /// The stored place a resolved name names; None for a name that is
    /// not a stored place (a constant, a built-in value).
    pub(crate) fn name_place(
        &self,
        n: Name,
        env: &Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Option<PlaceRef>> {
        let unbound = || Fault::from(Unsupported::new("a name the interpreter did not bind", at));
        let root = match n {
            Name::Local(_) | Name::Param(_) => {
                let name = self.bound_name(n).ok_or_else(unbound)?;
                let i = env.find(name, base).ok_or_else(unbound)?;
                if let Val::Ref(p) = &env.slots[i].1 {
                    return Ok(Some((**p).clone()));
                }
                Root::Local(i)
            }
            Name::OwnerField(_) => {
                let name = self.bound_name(n).ok_or_else(unbound)?;
                let i = self.owner_def(self.owner).field(name).ok_or_else(unbound)?;
                Root::Field(self.owner, i)
            }
            Name::Global(g)
                if self.model.typed.globals[g.index()].mutability == ast::Mutability::Var =>
            {
                let name = self.bound_name(n).ok_or_else(unbound)?;
                Root::Var(self.model.var(name).ok_or_else(unbound)?)
            }
            _ => return Ok(None),
        };
        Ok(Some(PlaceRef {
            root,
            path: Vec::new(),
        }))
    }

    fn name(&mut self, n: Name, e: &'a ast::Expr, env: &mut Env<'a>, base: usize) -> R<Val> {
        let at = self.text(&e.origin);
        if let Some(p) = self.name_place(n, env, base, at)? {
            return self.read(&p, env, at);
        }
        match n {
            Name::Global(_) => {
                let name = self.need(self.bound_name(n), at)?;
                self.constant(name, at)
            }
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
            Name::Single(_) => {
                let name = self.need(self.bound_name(n), at)?;
                Ok(Val::Actor(Some(self.single(name, at)?)))
            }
            _ => Err(Unsupported::new("a name the interpreter cannot read yet", at).into()),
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
            _ => None,
        }
    }

    /// `b.f`: a vector's component, or a field of the actor `b` names.
    fn field(
        &mut self,
        b: &'a ast::Expr,
        field: ast::FieldIx,
        e: &'a ast::Expr,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val> {
        let at = self.text(&e.origin);
        if let Type::V2 | Type::Vel2 = b.ty {
            return match (self.value(b, env, base)?, field.index()) {
                (Val::Vec2(x, _), 0) => Ok(Val::Num(x)),
                (Val::Vec2(_, y), 1) => Ok(Val::Num(y)),
                _ => Err(Unsupported::new(crate::value::MISTYPED, at).into()),
            };
        }
        let name = self
            .actor_field_name(&b.ty, field)
            .ok_or_else(|| Unsupported::new("a field the interpreter cannot read yet", at))?;
        let r = match self.value(b, env, base)? {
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
