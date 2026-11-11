//! Calls: a user `fn` or `proc` (by-value and `inout` parameters, 03 ▸
//! Callables) and the built-in functions (04 ▸ 6).

use ldh_check::ty::Ty;
use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{Arg, CallExpr, Expr};

use crate::depth::{BODY_WEIGHT, BUILTIN_WEIGHT, CALL_WEIGHT};
use crate::error::{Fault, R, Unsupported};
use crate::exec::{Exec, Outcome};
use crate::trail::{Env, Frame};
use crate::value::{Storage, Val, store_as};

/// The unwinding a call that stopped its trail starts; out of line, off
/// the frame nested calls stack.
#[inline(never)]
fn stopped(at: &str) -> Fault {
    Fault::Stopped(at.to_owned())
}

/// How a `fn` or `proc` call ended.
pub enum Called<'a> {
    Value(Val<'a>),
    /// Its body stopped the caller's trail (`goto`, the owner's `kill`).
    Stopped,
}

impl<'a> Exec<'_, 'a> {
    /// The value of a call expression. Nested calls stack this frame, the
    /// callee's and `eval`'s once per level, so each is kept small and the
    /// rare paths are out of line (tests/it/rv22/limits.rs).
    pub fn call(&mut self, c: CallExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        match c.callee() {
            Some(callee @ Expr::Name(n))
                if matches!(
                    self.res(callee.syntax()),
                    Some(Resolution::Item(Def::Fn | Def::Proc))
                ) =>
            {
                self.user_value(c, n.name().map(|n| n.text).unwrap_or(""), env, base)
            }
            _ => self.other_call(c, env, base),
        }
    }

    /// A `fn` or `proc` call's value.
    fn user_value(
        &mut self,
        c: CallExpr<'a>,
        name: &str,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        let at = c.0.text();
        let args: Vec<Arg<'a>> = c.args().collect();
        self.deeper(CALL_WEIGHT, at)?;
        let out = self.user_call(name, &args, env, base, at);
        self.shallower(CALL_WEIGHT);
        match out? {
            Called::Value(v) => Ok(v),
            Called::Stopped => Err(stopped(at)),
        }
    }

    /// A call of a built-in, a named stream's `rand`, or a task.
    fn other_call(&mut self, c: CallExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = c.0.text();
        let callee = self.need(c.callee(), at)?;
        let args: Vec<Arg<'a>> = c.args().collect();
        match callee {
            Expr::Name(n) => {
                let name = n.name().map(|n| n.text).unwrap_or("");
                match self.res(callee.syntax()) {
                    Some(Resolution::Item(Def::Task)) => {
                        Err(Unsupported::new("a task call (stage C)", at).into())
                    }
                    _ => {
                        let ty = self.ty(c.0);
                        self.builtin(name, &args, ty, None, env, base, at)
                    }
                }
            }
            Expr::Field(f) => {
                // `bag.rand(a, b)`: a named stream (04 ▸ 6, `rand` streams).
                let stream = f.base().and_then(|b| match b {
                    Expr::Name(n) if self.res(b.syntax()) == Some(&Resolution::Item(Def::Rng)) => {
                        n.name().map(|n| n.text)
                    }
                    _ => None,
                });
                let method = f.name().map(|n| n.text).unwrap_or("");
                match (stream, method) {
                    (Some(s), "rand") => {
                        let i = self
                            .model
                            .rngs
                            .iter()
                            .position(|r| r.name == s)
                            .map(|i| i + 1);
                        let ty = self.ty(c.0);
                        self.builtin("rand", &args, ty, i, env, base, at)
                    }
                    _ => Err(Unsupported::new("a method call", at).into()),
                }
            }
            _ => Err(Unsupported::new("a call of an expression", at).into()),
        }
    }

    /// A `fn` or `proc` call: parameters bound, the body run to its end (it
    /// never waits, 04 ▸ 4), the result converted to the return type. A
    /// proc runs in its caller's owner (03 ▸ Callables), so a bare `kill`
    /// or a `goto` in it stops the caller's trail.
    pub fn user_call(
        &mut self,
        name: &str,
        args: &[Arg<'a>],
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Called<'a>> {
        let bound = self.bind_args(name, args, env, base, at)?;
        self.run_body(name, bound, env, at)
    }

    /// A call's parameters bound to its arguments, or their defaults.
    fn bind_args(
        &mut self,
        name: &str,
        args: &[Arg<'a>],
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Vec<(&'a str, Val<'a>)>> {
        let (file, callable) = *self
            .model
            .callables
            .get(name)
            .ok_or_else(|| Unsupported::new("a callable", at))?;
        let sig = &self.model.program.symbols.callables[name];
        let params: Vec<_> = callable.params().collect();
        let mut bound = Vec::with_capacity(params.len());
        for (i, p) in params.iter().enumerate() {
            let pname = p.name().map(|n| n.text).unwrap_or("");
            let arg = args
                .iter()
                .find(|a| a.label().is_some_and(|l| l.text == pname))
                .or_else(|| args.get(i).filter(|a| a.label().is_none()));
            let v = match arg {
                Some(a) if a.is_ref() => {
                    let place = self.need(a.place(), at)?;
                    Val::Ref(Box::new(self.place(place, env, base)?))
                }
                Some(a) => self.eval(self.need(a.value(), at)?, env, base)?,
                None => {
                    let d = self.need(p.default(), at)?;
                    let saved = std::mem::replace(&mut self.file, file);
                    let v = self.eval(d, &mut Env::default(), 0);
                    self.file = saved;
                    v?
                }
            };
            let v = match v {
                Val::Ref(_) => v,
                v => store_as(v, &Storage::of(&sig.params[i].ty, at)?, at)?,
            };
            bound.push((pname, v));
        }
        Ok(bound)
    }

    /// Runs a callable's body with `bound` as its parameters.
    fn run_body(
        &mut self,
        name: &str,
        bound: Vec<(&'a str, Val<'a>)>,
        env: &mut Env<'a>,
        at: &str,
    ) -> R<Called<'a>> {
        let (file, callable) = self.model.callables[name];
        let sig = &self.model.program.symbols.callables[name];
        let body = self.need(callable.body(), at)?;
        let new_base = env.slots.len();
        env.slots.extend(bound);
        let mut frames = vec![Frame::block(body, env.slots.len())];
        // The body runs as its calling trail, so a `suspend others` in it
        // issues as that trail (review rv25 F4); it records no resume
        // point, since it never waits.
        let mut inner = Exec {
            model: self.model,
            world: &mut *self.world,
            owner: self.owner,
            label: self.label,
            file,
            running: crate::exec::Running::Body,
        };
        let out = match inner.deeper(BODY_WEIGHT, at) {
            Ok(()) => {
                let out = inner.run(&mut frames, env, new_base);
                inner.shallower(BODY_WEIGHT);
                out
            }
            Err(e) => Err(e),
        };
        env.slots.truncate(new_base);
        match out? {
            Outcome::Returned(v) if sig.ret != Ty::Unit => {
                Ok(Called::Value(store_as(v, &Storage::of(&sig.ret, at)?, at)?))
            }
            Outcome::Returned(_) | Outcome::Done => Ok(Called::Value(Val::Unit)),
            Outcome::Stopped => Ok(Called::Stopped),
            Outcome::Waiting(_) | Outcome::Break | Outcome::Continue => {
                Err(Unsupported::new("a fn or proc that waits or leaves its body", at).into())
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn builtin(
        &mut self,
        name: &str,
        args: &[Arg<'a>],
        ty: Option<&Ty>,
        stream: Option<usize>,
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Val<'a>> {
        self.deeper(BUILTIN_WEIGHT, at)?;
        let vals = self.eval_args(args, env, base, at);
        self.shallower(BUILTIN_WEIGHT);
        self.builtin_apply(name, vals?, ty, stream, at)
    }

    fn eval_args(
        &mut self,
        args: &[Arg<'a>],
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Vec<Val<'a>>> {
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval(self.need(a.value(), at)?, env, base)?);
        }
        Ok(vals)
    }
}
