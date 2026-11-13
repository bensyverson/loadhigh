//! Top-level constants: each is evaluated once, at its first read, and
//! kept, as the ROM folds them at build time. The constants a definition
//! names are evaluated before it in an explicit walk, so a long chain of
//! constants needs no deep recursion (review rv25 F2, F3); a fault met
//! there is kept, and reported only when a read reaches that constant
//! (review rv27 F2; open question 351, option (a), provisional).

use std::collections::HashSet;

use ldh_check::{Def, NodeKey, Resolution};
use ldh_syntax::ast::Expr;

use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::Val;

/// A constant's state once its first read has begun.
pub enum Constant {
    /// Its definition is being evaluated: a read now is a cycle.
    Evaluating,
    Done(Val),
    /// Its definition stopped with this fault, which a read reaching it
    /// reports. A constant cannot vary (the checker refuses one that
    /// could), so evaluating it again would give the same fault.
    Failed(Fault),
}

impl<'a> Exec<'_, 'a> {
    /// The value of constant `name`, read at `at`.
    pub(crate) fn constant(&mut self, name: &'a str, at: &str) -> R<Val> {
        if !self.model.consts.contains_key(name) {
            return Err(Unsupported::new("a constant without a value", at).into());
        }
        if !self.world.consts.contains_key(name) {
            self.settle(name)?;
        }
        match self.world.consts.get(name) {
            Some(Constant::Done(v)) => Ok(v.clone()),
            Some(Constant::Failed(f)) => Err(f.clone()),
            _ => Err(Fault::limit(Limit::ConstantCycle, at)),
        }
    }

    /// Evaluates `name` and each constant its definition names that has no
    /// state yet, depth first, each after the constants it names. A name
    /// that closes a cycle is left to the read that reaches it, which finds
    /// it `Evaluating`; so is a constant read only inside a `fn` the
    /// definition calls, which its read evaluates then, through `constant`.
    /// Gives back only `name`'s own depth or cycle fault
    /// (`evaluate_constant`).
    fn settle(&mut self, name: &'a str) -> R<()> {
        let mut stack = vec![(name, self.const_deps(name), 0)];
        let mut on_stack = HashSet::from([name]);
        while let Some((top, deps, next)) = stack.last_mut() {
            let top = *top;
            let Some(&dep) = deps.get(*next) else {
                stack.pop();
                on_stack.remove(top);
                let out = self.evaluate_constant(top);
                if stack.is_empty() {
                    return out;
                }
                continue;
            };
            *next += 1;
            if on_stack.contains(dep) || self.world.consts.contains_key(dep) {
                continue;
            }
            on_stack.insert(dep);
            stack.push((dep, self.const_deps(dep), 0));
        }
        Ok(())
    }

    /// Evaluates `name`'s definition and keeps its value, in its written
    /// type where it has one (review rv32 F2: `let Z: u8 = 250` is a `u8`,
    /// so `Z + 10` wraps as the checker types it; it was the literal 250),
    /// or its fault. A
    /// depth fault depends on how deep the read began, and a cycle on which
    /// constants were being evaluated around it, not on the definition, so
    /// either is given back instead, and the next read tries again.
    fn evaluate_constant(&mut self, name: &'a str) -> R<()> {
        let (file, init) = self.model.consts[name];
        self.world.consts.insert(name, Constant::Evaluating);
        let saved = std::mem::replace(&mut self.file, file);
        // Of its written type, or its literal's, already: the typed AST
        // fitted it (part 12 ▸ The typed AST 2).
        let scope = self.scope;
        // Weighed: a constant read inside a `fn` its definition calls
        // evaluates here, once per level of such a chain (depth.rs).
        let v = match self.deeper(crate::depth::CONST_WEIGHT, init.syntax().text()) {
            Ok(()) => {
                let v = self.eval(init, &mut Env::default(), 0);
                self.shallower(crate::depth::CONST_WEIGHT);
                v
            }
            Err(e) => Err(e),
        };
        self.scope = scope;
        self.file = saved;
        match v {
            Ok(v) => {
                self.world.consts.insert(name, Constant::Done(v));
            }
            Err(e @ Fault::Limit(Limit::Depth | Limit::ConstantCycle, _)) => {
                self.world.consts.remove(name);
                return Err(e);
            }
            Err(e) => {
                self.world
                    .consts
                    .insert(name, Constant::Failed(e.outside_trail()));
            }
        }
        Ok(())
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
