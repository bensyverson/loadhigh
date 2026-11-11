//! Calls: a user `fn` or `proc` (by-value and `inout` parameters, 03 ▸
//! Callables) and the built-in functions (04 ▸ 6).

use ldh_check::ty::Ty;
use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{Arg, CallExpr, Expr};
use ldh_tables::{Scalar, Value, ceil, floor, round};

use crate::arith::typed_pair;
use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::{Exec, Outcome};
use crate::trail::{Env, Frame};
use crate::value::{Storage, Val, scalar_of, store_as};

impl<'a> Exec<'_, 'a> {
    /// The value of a call expression.
    pub fn call(&mut self, c: CallExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = c.0.text();
        let callee = self.need(c.callee(), at)?;
        let args: Vec<Arg<'a>> = c.args().collect();
        match callee {
            Expr::Name(n) => {
                let name = n.name().map(|n| n.text).unwrap_or("");
                match self.res(callee.syntax()) {
                    Some(Resolution::Item(Def::Fn | Def::Proc)) => {
                        self.user_call(name, &args, env, base, at)
                    }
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
    /// never waits, 04 ▸ 4), the result converted to the return type.
    pub fn user_call(
        &mut self,
        name: &str,
        args: &[Arg<'a>],
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Val<'a>> {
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
        let body = self.need(callable.body(), at)?;
        let new_base = env.slots.len();
        env.slots.extend(bound);
        let mut frames = vec![Frame::block(body, env.slots.len())];
        let mut inner = Exec {
            model: self.model,
            world: &mut *self.world,
            owner: self.owner,
            label: None,
            file,
        };
        let out = inner.run(&mut frames, env, new_base);
        env.slots.truncate(new_base);
        match out? {
            Outcome::Returned(v) if sig.ret != Ty::Unit => {
                store_as(v, &Storage::of(&sig.ret, at)?, at)
            }
            Outcome::Returned(_) | Outcome::Done => Ok(Val::Unit),
            Outcome::Waiting(_) | Outcome::Stopped => {
                Err(Unsupported::new("a fn or proc that waits or stops its trail", at).into())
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
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval(self.need(a.value(), at)?, env, base)?);
        }
        match (name, vals.as_slice()) {
            ("abs", [Val::IntLit(n)]) => Ok(Val::IntLit(n.abs())),
            ("abs", [Val::Num(v)]) => {
                // `abs` of a signed minimum overflows (04 ▸ 6).
                if v.ty().signed() && v.raw() == v.ty().lo() {
                    return Err(DebugCheck::AbsOverflow(*v).into());
                }
                Ok(Val::Num(Value::new(v.raw().abs(), v.ty())))
            }
            ("min" | "max", [a, b]) => self.extreme(name == "max", a, b, at),
            ("clamp", [v, lo, hi]) => {
                let low = self.extreme(true, v, lo, at)?;
                self.extreme(false, &low, hi, at)
            }
            ("sign", [v]) => {
                let raw = match v {
                    Val::Num(n) => n.raw(),
                    v => v.int(at)?,
                };
                Ok(Val::Num(Value::new(raw.signum(), Scalar::I8)))
            }
            ("floor", [Val::Num(v)]) => Ok(Val::Num(floor(*v))),
            ("ceil", [Val::Num(v)]) => Ok(Val::Num(ceil(*v))),
            ("round", [Val::Num(v)]) => Ok(Val::Num(round(*v))),
            ("rand", [lo, hi]) => {
                let (lo, hi) = (lo.int(at)?, hi.int(at)?);
                let s = &mut self.world.rng[stream.unwrap_or(0)];
                let r = i64::from(s.rand(lo as i16, hi as i16));
                // Typed as a literal is: the checker's type, or none for
                // two bare literals (04 ▸ 6, `rand`).
                Ok(match ty.and_then(scalar_of) {
                    Some(t) => Val::Num(Value::new(r, t)),
                    None => Val::IntLit(r),
                })
            }
            _ => {
                Err(Unsupported::new("a built-in call the interpreter does not run yet", at).into())
            }
        }
    }

    fn extreme(&self, max: bool, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
        if let (Val::IntLit(x), Val::IntLit(y)) = (a, b) {
            return Ok(Val::IntLit(if max { *x.max(y) } else { *x.min(y) }));
        }
        let (x, y) = typed_pair(a, b, at)?;
        let f = if max {
            ldh_tables::max
        } else {
            ldh_tables::min
        };
        f(x, y).map(Val::Num).map_err(|e| Fault::arith(e, at))
    }
}
