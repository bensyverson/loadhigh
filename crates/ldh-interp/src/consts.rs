//! Top-level constants (a typed `let`; an untyped one is its literal at
//! each use, part 12 ▸ The sugar table): each is evaluated once, at its
//! first read, and kept, as the ROM folds them at build time. The
//! constants a definition names are evaluated before it in an explicit
//! walk, so a long chain of constants needs no deep recursion (review rv25
//! F2, F3); a fault met there is kept, and reported only when a read
//! reaches that constant (review rv27 F2; open question 351, option (a),
//! provisional).

use std::collections::HashSet;

use ldh_ir::ast::{
    Arg, Expr, ExprKind, GlobalId, MenuOption, MenuSource, Mutability, Name, PlaceBase, PlaceSeg,
    Speed, TemplatePart, Wait,
};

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
    /// The definition of constant `g`, if it is one with a value.
    fn definition(&self, g: GlobalId) -> Option<&'a Expr> {
        let d = self.model.typed.globals.get(g.index())?;
        match d.mutability {
            Mutability::Let => d.value.as_ref(),
            Mutability::Var => None,
        }
    }

    /// The value of constant `g`, read at `at`.
    pub(crate) fn constant(&mut self, g: GlobalId, at: &str) -> R<Val> {
        if self.definition(g).is_none() {
            return Err(Unsupported::new("a constant without a value", at).into());
        }
        if !self.world.consts.contains_key(&g) {
            self.settle(g)?;
        }
        match self.world.consts.get(&g) {
            Some(Constant::Done(v)) => Ok(v.clone()),
            Some(Constant::Failed(f)) => Err(f.clone()),
            _ => Err(Fault::limit(Limit::ConstantCycle, at)),
        }
    }

    /// Evaluates `g` and each constant its definition names that has no
    /// state yet, depth first, each after the constants it names. A name
    /// that closes a cycle is left to the read that reaches it, which finds
    /// it `Evaluating`; so is a constant read only inside a `fn` the
    /// definition calls, which its read evaluates then, through `constant`.
    /// Gives back only `g`'s own depth or cycle fault (`evaluate_constant`).
    fn settle(&mut self, g: GlobalId) -> R<()> {
        let mut stack = vec![(g, self.const_deps(g), 0)];
        let mut on_stack = HashSet::from([g]);
        while let Some((top, deps, next)) = stack.last_mut() {
            let top = *top;
            let Some(&dep) = deps.get(*next) else {
                stack.pop();
                on_stack.remove(&top);
                let out = self.evaluate_constant(top);
                if stack.is_empty() {
                    return out;
                }
                continue;
            };
            *next += 1;
            if on_stack.contains(&dep) || self.world.consts.contains_key(&dep) {
                continue;
            }
            on_stack.insert(dep);
            stack.push((dep, self.const_deps(dep), 0));
        }
        Ok(())
    }

    /// Evaluates `g`'s definition and keeps its value, of its written type
    /// already (the typed AST fitted it: review rv32 F2, `let Z: u8 = 250`
    /// is a `u8`, so `Z + 10` wraps as the checker types it), or its fault.
    /// A depth fault depends on how deep the read began, and a cycle on
    /// which constants were being evaluated around it, not on the
    /// definition, so either is given back instead, and the next read tries
    /// again.
    fn evaluate_constant(&mut self, g: GlobalId) -> R<()> {
        let Some(init) = self.definition(g) else {
            return Ok(());
        };
        self.world.consts.insert(g, Constant::Evaluating);
        // Weighed: a constant read inside a `fn` its definition calls
        // evaluates here, once per level of such a chain (depth.rs).
        let v = match self.deeper(crate::depth::CONST_WEIGHT, self.text(&init.origin)) {
            Ok(()) => {
                let v = self.value(init, &mut Env::default(), 0);
                self.shallower(crate::depth::CONST_WEIGHT);
                v
            }
            Err(e) => Err(e),
        };
        match v {
            Ok(v) => {
                self.world.consts.insert(g, Constant::Done(v));
            }
            Err(e @ Fault::Limit(Limit::Depth | Limit::ConstantCycle, _)) => {
                self.world.consts.remove(&g);
                return Err(e);
            }
            Err(e) => {
                self.world
                    .consts
                    .insert(g, Constant::Failed(e.outside_trail()));
            }
        }
        Ok(())
    }

    /// The constants `g`'s definition names, outside the bodies of the
    /// callables it calls: a walk with a list, since a definition nests as
    /// deep as the source does.
    fn const_deps(&self, g: GlobalId) -> Vec<GlobalId> {
        let mut out = Vec::new();
        let mut todo: Vec<&'a Expr> = self.definition(g).into_iter().collect();
        while let Some(e) = todo.pop() {
            if let ExprKind::Name(Name::Global(d)) = e.kind
                && self.definition(d).is_some()
            {
                out.push(d);
            }
            children(&e.kind, &mut todo);
        }
        out
    }
}

/// The expressions `k` holds directly, places' and waits' included.
fn children<'a>(k: &'a ExprKind, todo: &mut Vec<&'a Expr>) {
    use ExprKind as K;
    let args = |args: &'a [Arg], todo: &mut Vec<&'a Expr>| {
        for a in args {
            match a {
                Arg::Value(e) => todo.push(e),
                Arg::Inout(p) => {
                    if let PlaceBase::ActorField { actor, .. } = &p.base {
                        todo.push(actor);
                    }
                    for s in &p.segs {
                        if let PlaceSeg::Index { index, .. } = s {
                            todo.push(index);
                        }
                    }
                }
            }
        }
    };
    match k {
        K::Template(parts) => {
            for p in parts {
                if let TemplatePart::Hole { value, .. } = p {
                    todo.push(value);
                }
            }
        }
        K::Field { base, .. } | K::OptField { base, .. } | K::Alive(base) | K::OptAlive(base) => {
            todo.push(base)
        }
        K::Unary { operand: e, .. } | K::Convert { value: e, .. } | K::Is { value: e, .. } => {
            todo.push(e)
        }
        K::Index { base: a, index: b }
        | K::Coalesce {
            value: a,
            default: b,
        }
        | K::Binary { lhs: a, rhs: b, .. }
        | K::Vector { x: a, y: b } => todo.extend([&**a, &**b]),
        K::If {
            cond,
            then,
            otherwise,
        } => todo.extend([&**cond, &**then, &**otherwise]),
        K::ArrayRule {
            from, to, element, ..
        } => todo.extend([&**from, &**to, &**element]),
        K::Call(c) | K::ChainCall(c) => args(&c.args, todo),
        K::Record { fields: es, .. } | K::Variant { payload: es, .. } | K::Array(es) => {
            todo.extend(es.iter())
        }
        K::Spawn(s) => todo.extend(s.args.iter().map(|a| &a.value)),
        K::Await(w) => match &**w {
            Wait::Task(c) => args(&c.args, todo),
            Wait::Say { text, speed } => {
                todo.push(text);
                if let Some(Speed::Frames(e)) = speed {
                    todo.push(e);
                }
            }
            Wait::Fade { frames, .. } => todo.push(frames),
            Wait::Menu(m) => {
                match &m.source {
                    MenuSource::Items(es) => todo.extend(es.iter()),
                    MenuSource::Targets(e) => todo.push(e),
                }
                for o in &m.options {
                    match o {
                        MenuOption::At { x, y } => todo.extend([x, y]),
                        MenuOption::Disabled(es) => todo.extend(es.iter()),
                        MenuOption::Start(e) => todo.push(e),
                        MenuOption::Wrap | MenuOption::Axis(_) | MenuOption::Cursor(_) => {}
                    }
                }
            }
            Wait::Dialog { text, choice } => {
                todo.push(text);
                todo.extend(choice.iter());
            }
        },
        K::Error
        | K::Const(_)
        | K::Text(_)
        | K::None
        | K::Name(_)
        | K::Member(_)
        | K::Row(..)
        | K::Frame { .. }
        | K::Frames(_)
        | K::Anim { .. }
        | K::TileKind { .. }
        | K::Button { .. }
        | K::SceneMap(_)
        | K::Default(_) => {}
    }
}
