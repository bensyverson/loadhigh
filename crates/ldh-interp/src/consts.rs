//! Top-level constants: each is evaluated once, at its first read, and
//! kept, as the ROM folds them at build time. The constants a definition
//! names are evaluated before it in an explicit walk, so a long chain of
//! constants needs no deep recursion (review rv25 F2, F3).

use std::collections::HashSet;

use ldh_check::{Def, NodeKey, Resolution};
use ldh_syntax::ast::Expr;

use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::Val;

/// A constant's state once its first read has begun.
pub enum Constant<'a> {
    /// Its definition is being evaluated: a read now is a cycle.
    Evaluating,
    Done(Val<'a>),
}

impl<'a> Exec<'_, 'a> {
    /// The value of constant `name`, read at `at`.
    pub(crate) fn constant(&mut self, name: &'a str, at: &str) -> R<Val<'a>> {
        if !self.model.consts.contains_key(name) {
            return Err(Unsupported::new("a constant without a value", at).into());
        }
        if !self.world.consts.contains_key(name) {
            self.settle(name)?;
        }
        match self.world.consts.get(name) {
            Some(Constant::Done(v)) => Ok(v.clone()),
            _ => Err(Fault::limit(Limit::ConstantCycle, at)),
        }
    }

    /// Evaluates `name` and each constant its definition names that has no
    /// value yet, depth first, each after the constants it names. A
    /// constant read only inside a `fn` the definition calls is not seen
    /// here; its read evaluates it then, through `constant`.
    fn settle(&mut self, name: &'a str) -> R<()> {
        let mut stack = vec![(name, self.const_deps(name), 0)];
        let mut on_stack = HashSet::from([name]);
        while let Some((top, deps, next)) = stack.last_mut() {
            let top = *top;
            let Some(&dep) = deps.get(*next) else {
                stack.pop();
                on_stack.remove(top);
                self.evaluate_constant(top)?;
                continue;
            };
            *next += 1;
            if on_stack.contains(dep) {
                let at = self.model.consts[dep].1.syntax().text();
                return Err(Fault::limit(Limit::ConstantCycle, at));
            }
            // One being evaluated already is a cycle its read reports.
            if self.world.consts.contains_key(dep) {
                continue;
            }
            on_stack.insert(dep);
            stack.push((dep, self.const_deps(dep), 0));
        }
        Ok(())
    }

    fn evaluate_constant(&mut self, name: &'a str) -> R<()> {
        let (file, init) = self.model.consts[name];
        self.world.consts.insert(name, Constant::Evaluating);
        let saved = std::mem::replace(&mut self.file, file);
        let v = self.eval(init, &mut Env::default(), 0);
        self.file = saved;
        match v {
            Ok(v) => {
                self.world.consts.insert(name, Constant::Done(v));
                Ok(())
            }
            Err(e) => {
                self.world.consts.remove(name);
                Err(e)
            }
        }
    }

    /// The constants `name`'s definition names, by the checker's
    /// resolutions.
    fn const_deps(&self, name: &str) -> Vec<&'a str> {
        let (file, init) = self.model.consts[name];
        let resolutions = &self.model.program.resolutions;
        let mut out = Vec::new();
        let mut todo = vec![init.syntax()];
        while let Some(n) = todo.pop() {
            if let Some(Expr::Name(r)) = Expr::cast(n)
                && resolutions.get(&NodeKey::of(file, n)) == Some(&Resolution::Item(Def::Const))
                && let Some(word) = r.name()
                && self.model.consts.contains_key(word.text)
            {
                out.push(word.text);
            }
            todo.extend(n.children());
        }
        out
    }
}
