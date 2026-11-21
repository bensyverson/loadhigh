//! Calls: a user `fn` or `proc` (by-value and `inout` parameters, 03 ▸
//! Callables) and the built-in functions (04 ▸ 6). Every call comes from
//! the typed AST, positional and complete (design part 12 ▸ The typed AST
//! 5), in an expression or as a statement.

use ldh_ir::ast::{self, Arg, CallableId, Callee, ParamIx, Type};

use crate::depth::{BODY_WEIGHT, BUILTIN_WEIGHT, CALL_WEIGHT};
use crate::error::{Fault, R, Unsupported};
use crate::exec::{Exec, Outcome};
use crate::trail::{Env, Frame, Key};
use crate::value::{Storage, Val, store_as};

/// The unwinding a call that stopped its trail starts; out of line, off
/// the frame nested calls stack.
#[inline(never)]
fn stopped(at: &str) -> Fault {
    Fault::Stopped(at.to_owned())
}

/// The stop for a body with a result that reached its end (D-NO-RETURN's,
/// a checker defect); out of line, off the call's frame.
#[inline(never)]
pub(crate) fn no_return(at: &str) -> Fault {
    Unsupported::new(crate::error::NO_RETURN, at).into()
}

/// How a `fn` or `proc` call ended.
pub enum Called {
    Value(Val),
    /// Its body stopped the caller's trail (`goto`, the owner's `kill`).
    Stopped,
}

impl<'a> Exec<'_, 'a> {
    /// The value of a call expression. Nested calls stack this frame, the
    /// callee's and `value`'s once per level, so each is kept small and the
    /// rare paths are out of line (tests/it/rv22/limits.rs).
    pub fn call(
        &mut self,
        c: &'a ast::Call,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        match c.callee {
            Callee::Fn(id) | Callee::Proc(id) => self.user_value(c, id, e, env, base),
            Callee::Builtin(b) => self.builtin(b, c, e, env, base),
            Callee::Task(_) => {
                Err(Unsupported::new("a task call (stage C)", self.text(&e.origin)).into())
            }
            Callee::Ring(_) => self.ring_call(c, &e.ty, None, env, base, self.text(&e.origin)),
        }
    }

    /// A `fn` or `proc` call's value.
    fn user_value(
        &mut self,
        c: &'a ast::Call,
        id: CallableId,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        let at = self.text(&e.origin);
        self.deeper(CALL_WEIGHT, at)?;
        let out = self.typed_call(c, id, env, base, at);
        self.shallower(CALL_WEIGHT);
        match out? {
            Called::Value(v) => Ok(v),
            Called::Stopped => Err(stopped(at)),
        }
    }

    /// A typed call, in an expression or as a statement: one argument per
    /// parameter, in order, each already of its parameter's type (a
    /// left-out one its default), then the body, run to its end (it never
    /// waits, 04 ▸ 4). A proc runs in its caller's owner (03 ▸ Callables),
    /// so a bare `kill` or a `goto` in it stops the caller's trail.
    pub(crate) fn typed_call(
        &mut self,
        c: &'a ast::Call,
        id: CallableId,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Called> {
        let mut bound = Vec::with_capacity(c.args.len());
        for (i, a) in c.args.iter().enumerate() {
            let v = match a {
                Arg::Value(x) => self.value(x, env, base)?,
                Arg::Inout(place) => Val::Ref(Box::new(self.typed_place(place, env, base)?)),
            };
            bound.push((Key::Param(ParamIx(i as u32)), v));
        }
        if let Some(s) = self.model.sound.as_ref() {
            let first = bound.first().map(|(_, v)| v);
            s.check(self.model, self.world.scene_index, id, first, at)?;
        }
        self.run_body(id, bound, env, at)
    }

    /// Runs callable `id`'s body with `bound` as its parameters.
    fn run_body(
        &mut self,
        id: CallableId,
        bound: Vec<(Key, Val)>,
        env: &mut Env,
        at: &str,
    ) -> R<Called> {
        let decl = &self.model.typed.callables[id.index()];
        let new_base = env.slots.len();
        env.bind(bound);
        let mut frames = vec![Frame::block(&decl.body.block, env.slots.len())];
        // The body runs as its calling trail, so a `suspend others` in it
        // issues as that trail (review rv25 F4); it records no resume
        // point, since it never waits.
        let mut inner = Exec {
            model: self.model,
            world: &mut *self.world,
            owner: self.owner,
            label: self.label,
            running: crate::exec::Running::Body,
            tear: self.tear,
        };
        // A write after the call is the calling statement's (wlog.rs).
        let calling = inner.world.cur;
        let out = match inner.deeper(BODY_WEIGHT, at) {
            Ok(()) => {
                let out = inner.run(&mut frames, env, new_base);
                inner.shallower(BODY_WEIGHT);
                out
            }
            Err(e) => Err(e),
        };
        inner.world.cur = calling;
        env.slots.truncate(new_base);
        // The value is of the declared return type already (the typed AST
        // fitted it at the `return`); a store checks it is.
        match out? {
            Outcome::Returned(v) if decl.returns != Type::Unit => Ok(Called::Value(store_as(
                v,
                &Storage::of_type(&decl.returns, self.model.typed, at)?,
                at,
            )?)),
            Outcome::Done if decl.returns != Type::Unit => Err(no_return(at)),
            Outcome::Returned(_) | Outcome::Done => Ok(Called::Value(Val::Unit)),
            Outcome::Stopped => Ok(Called::Stopped),
            Outcome::Waiting(_) | Outcome::Break | Outcome::Continue => {
                Err(Unsupported::new("a fn or proc that waits or leaves its body", at).into())
            }
        }
    }

    /// A built-in call: its arguments, then its value.
    fn builtin(
        &mut self,
        b: ast::Builtin,
        c: &'a ast::Call,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        let at = self.text(&e.origin);
        if let (ast::Builtin::Count | ast::Builtin::First, [Arg::Value(pool)]) =
            (b, c.args.as_slice())
        {
            return self.pool_builtin(b, pool, &e.ty, (env, base), at);
        }
        if let (ast::Builtin::Shown, [Arg::Value(t)]) = (b, c.args.as_slice()) {
            return self.shown_call(t, env, base);
        }
        if let (ast::Builtin::Played, [Arg::Value(s)]) = (b, c.args.as_slice()) {
            return self.played_call(s, env, base, at);
        }
        if let (ast::Builtin::Any | ast::Builtin::All, [Arg::Value(set), Arg::Value(pred)]) =
            (b, c.args.as_slice())
        {
            self.deeper(BUILTIN_WEIGHT, at)?;
            let v = self.any_all(b == ast::Builtin::Any, set, pred, env, base, at);
            self.shallower(BUILTIN_WEIGHT);
            return v;
        }
        self.deeper(BUILTIN_WEIGHT, at)?;
        let vals = self.eval_args(&c.args, env, base, at);
        self.shallower(BUILTIN_WEIGHT);
        self.builtin_apply(b, vals?, &e.ty, at)
    }

    fn eval_args(&mut self, args: &'a [Arg], env: &mut Env, base: usize, at: &str) -> R<Vec<Val>> {
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            match a {
                Arg::Value(x) => vals.push(self.value(x, env, base)?),
                Arg::Inout(_) => {
                    return Err(Unsupported::new("a built-in with an inout argument", at).into());
                }
            }
        }
        Ok(vals)
    }
}

/// The runtime's own call of proc `id` with `args`, outside any statement:
/// the scene's start stopping a voice (sound.rs), which no ownership
/// check applies to.
pub(crate) fn run_proc<'a>(
    model: &crate::model::Model<'a>,
    world: &mut crate::memory::World<'a>,
    id: CallableId,
    args: Vec<Val>,
    at: &str,
) -> R<()> {
    let bound = (0u32..)
        .zip(args)
        .map(|(i, v)| (Key::Param(ParamIx(i)), v))
        .collect();
    let mut exec = Exec {
        model,
        world,
        owner: crate::memory::OwnerId::Scene,
        label: None,
        running: crate::exec::Running::Trail,
        tear: crate::trail::Opted::default(),
    };
    exec.run_body(id, bound, &mut Env::default(), at)
        .map(|_| ())
}
