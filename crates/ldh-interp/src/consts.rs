//! Top-level constants (a typed `let`; an untyped one is its literal at
//! each use, part 12 ▸ The sugar table): every one is evaluated once,
//! before the program runs, in declaration order, and kept, as the ROM
//! folds them at build time; one whose evaluation faults stops the run
//! before tick 0, read or not, and `ldh check` reports it (rulings ▸
//! Fifty-first round 1, question 351; [`every_constant`], which
//! const_check.rs and power-on call), unless the fault is the
//! interpreter's own gap ([`is_gap`]), which stops a run only when a read
//! reaches it (review rv125 F2). The constants a definition names
//! are evaluated before it in an explicit walk, so a long chain of
//! constants needs no deep recursion (review rv25 F2, F3); a fault met
//! there is kept as that constant's, so a definition that names it in an
//! operand it does not take (`false && B > 1`) still computes (review rv27
//! F2).

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{
    Arg, Expr, ExprKind, GlobalId, MenuOption, MenuSource, Mutability, Name, PlaceBase, PlaceSeg,
    Speed, TemplatePart, Wait,
};

use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Running};
use crate::memory::{OwnerId, World};
use crate::model::Model;
use crate::trail::{Env, Opted};
use crate::value::Val;

/// A constant's state once its first read has begun.
pub enum Constant {
    /// Its definition is being evaluated: a read now is a cycle.
    Evaluating,
    Done(Val),
    /// Its definition stopped with this fault, its own or
    /// [`Fault::ConstantFailed`] when it read a constant that failed. A
    /// constant cannot vary (the checker refuses one that could), so
    /// evaluating it again would give the same fault.
    Failed(Fault),
}

/// Whether `f` is the interpreter's own gap, not the program's fault: a
/// construct it does not run yet, or an expression nested past its stack,
/// which the ROM's fold does not share. Power-on passes over a constant
/// that stops on one, and its first read stops instead (04 Revision 372,
/// corrected), and `ldh check` does not report it (08 ▸ D-LET-FAULTS).
pub(crate) fn is_gap(f: &Fault) -> bool {
    matches!(
        f,
        Fault::Unsupported(_) | Fault::Stopped(_) | Fault::Limit(Limit::Depth, _)
    )
}

/// Evaluates every top-level constant of the program before it runs, in
/// declaration order (by file, then place), each under the step budget a
/// tick gets, and gives each constant's own fault, in that order: not a
/// constant's that faulted only by reading one that faulted, which is
/// that one's cause. `world` is a run's before power-on (lib.rs ▸ ready).
pub(crate) fn every_constant<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
) -> Vec<(GlobalId, Fault)> {
    let mut exec = Exec {
        model,
        world,
        owner: OwnerId::Scene,
        label: None,
        running: Running::Trail,
        tear: Opted::default(),
    };
    let mut order: Vec<(GlobalId, (u32, u32))> = model
        .typed
        .globals
        .iter()
        .enumerate()
        .map(|(i, d)| (GlobalId(i as u32), (d.origin.file.0, d.origin.span.start)))
        .filter(|&(g, _)| exec.definition(g).is_some())
        .collect();
    order.sort_by_key(|&(_, at)| at);
    // A depth or cycle fault is not kept as a state (evaluate_constant):
    // it is the one `settle` gives back.
    let mut given_back = HashMap::new();
    for &(g, _) in &order {
        if exec.world.consts.contains_key(&g) {
            continue;
        }
        if let Err(f) = exec.settle(g) {
            given_back.insert(g, f);
        }
    }
    exec.world.steps = 0;
    order
        .iter()
        .filter_map(|&(g, _)| match exec.world.consts.get(&g) {
            Some(Constant::Failed(Fault::ConstantFailed(_))) => None,
            Some(Constant::Failed(f)) => Some((g, f.clone())),
            _ => given_back.remove(&g).map(|f| (g, f)),
        })
        .collect()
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
            Some(Constant::Failed(_)) => Err(self.failed_read(g)),
            _ => Err(Fault::limit(Limit::ConstantCycle, at)),
        }
    }

    /// The fault a read of failed constant `g` stops with: the cause's own
    /// when it is the interpreter's gap, which power-on passed over
    /// ([`is_gap`]), so the stop names the construct in the definition;
    /// otherwise [`Fault::ConstantFailed`], which no run reaches, since
    /// power-on stops on the cause first.
    fn failed_read(&self, g: GlobalId) -> Fault {
        let mut at = g;
        // A chain of reads of failed constants ends at its cause; each
        // link is a distinct constant, since a cycle is never kept.
        for _ in 0..=self.model.typed.globals.len() {
            match self.world.consts.get(&at) {
                Some(Constant::Failed(Fault::ConstantFailed(d))) => at = *d,
                Some(Constant::Failed(f)) if is_gap(f) => return f.clone(),
                _ => break,
            }
        }
        Fault::ConstantFailed(g)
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
    /// again. The definition runs under a step budget of its own, as a
    /// tick does, and the steps of a definition being evaluated around it
    /// (one whose `fn` reads `g`) go on where they were after.
    fn evaluate_constant(&mut self, g: GlobalId) -> R<()> {
        let Some(init) = self.definition(g) else {
            return Ok(());
        };
        let outer_steps = std::mem::take(&mut self.world.steps);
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
        self.world.steps = outer_steps;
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
