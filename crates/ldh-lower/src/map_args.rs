//! Which maps a `proc`'s or `fn`'s map parameter can name, scene by scene
//! (question 725 (b), rulings ▸ Ninety-sixth round 4; patterns.md Errata
//! 62): the maps its call sites pass, each in the scenes the caller runs
//! in, followed through a caller's own map parameter. run_scenes.rs ▸
//! ram_map_reach refuses a read through the parameter only where it can
//! name a `ram` map the scene it runs in does not show.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ldh_ir::ast::{self, Arg, AssetId, BuiltinValue, ExprKind, Name};

use crate::code::{Lower, ScriptCode};
use crate::model::Model;

/// What a map argument names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapArg {
    /// This map, in every scene.
    Named(AssetId),
    /// The running scene's `map`: the map that scene names.
    Shown,
    /// The calling routine's own parameter, by index.
    Param(usize),
    /// Any map of its tileset: a `var`, a field, a computed value.
    Any,
}

/// One K1 call's map arguments: the callee, and each map parameter's
/// index with what its argument names.
#[derive(Clone, Debug)]
pub(crate) struct MapCall {
    pub callee: usize,
    pub args: Vec<(usize, MapArg)>,
}

/// What a map value can name in one scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MapName {
    /// Any map of its tileset.
    Any,
    /// This map.
    Map(AssetId),
    /// The scene's own `map`, the one it chose at its start.
    Chosen,
}

/// What one map parameter can name, by scene (walk order).
pub(crate) type Names = BTreeMap<usize, BTreeSet<MapName>>;

/// What scene `s`'s own `map` names there: the map its setting names, the
/// one it chose, or, with no map (which the interpreter stops), any.
pub(crate) fn own_map(m: &Model<'_>, s: usize) -> MapName {
    match crate::scene_maps::named(m, s) {
        Some((a, _)) => MapName::Map(a),
        None if crate::scene_maps::choices(m, s).is_some() => MapName::Chosen,
        None => MapName::Any,
    }
}

/// Whether a value of type `t` is a map.
pub(crate) fn is_map(t: &ast::Type) -> bool {
    matches!(t, ast::Type::Map(_) | ast::Type::Asset(ast::AssetKind::Map))
}

impl Lower<'_> {
    /// Records a K1 call of `callee`'s map arguments.
    pub(crate) fn record_map_call(&mut self, callee: usize, args: &[Arg]) {
        let params = &self.m.p.callables[callee].params;
        let args: Vec<(usize, MapArg)> = params
            .iter()
            .zip(args)
            .enumerate()
            .filter(|(_, (p, _))| is_map(&p.ty))
            .flat_map(|(i, (_, a))| {
                let names = match a {
                    Arg::Value(e) => self.map_arg(e),
                    Arg::Inout(_) => vec![MapArg::Any],
                };
                names.into_iter().map(move |n| (i, n))
            })
            .collect();
        if !args.is_empty() {
            self.map_calls.push(MapCall { callee, args });
        }
    }

    /// What each map parameter of task `callee` names at a call with `args`
    /// (the call site's frame carries it; a task is inlined in a trail's
    /// code, so what its body does with the parameter is checked against
    /// these, as a routine's is against its callers').
    pub(crate) fn task_map_names(&self, callee: usize, args: &[Arg]) -> Vec<(usize, Vec<MapArg>)> {
        let params = &self.m.p.callables[callee].params;
        params
            .iter()
            .zip(args)
            .enumerate()
            .filter(|(_, (p, _))| is_map(&p.ty))
            .map(|(i, (_, a))| match a {
                Arg::Value(e) => (i, self.map_arg(e)),
                Arg::Inout(_) => (i, vec![MapArg::Any]),
            })
            .collect()
    }

    /// What the argument `e` can name: one answer, or, for a task's own
    /// parameter, each of the maps its call sites pass.
    fn map_arg(&self, e: &ast::Expr) -> Vec<MapArg> {
        vec![match &e.kind {
            ExprKind::Name(Name::Asset(a)) => MapArg::Named(*a),
            ExprKind::Name(Name::Builtin(BuiltinValue::Map)) => MapArg::Shown,
            ExprKind::SceneMap(s) => match crate::scene_maps::named(self.m, self.m.scene_ix(*s)) {
                Some((a, _)) => MapArg::Named(a),
                None => MapArg::Any,
            },
            // A routine's own parameter.
            ExprKind::Name(Name::Param(i)) if self.routine.is_some() && self.tasks.is_empty() => {
                MapArg::Param(i.index())
            }
            // A task's own parameter: the maps its call sites passed.
            ExprKind::Name(Name::Param(i)) => return self.task_param_names(i.index()),
            _ => MapArg::Any,
        }]
    }

    /// The maps parameter `i` of the innermost task (or placed proc) being
    /// lowered can name; any of its tileset where no call site said.
    pub(crate) fn task_param_names(&self, i: usize) -> Vec<MapArg> {
        self.tasks
            .last()
            .and_then(|f| f.maps.iter().find(|(p, _)| *p == i))
            .map_or_else(|| vec![MapArg::Any], |(_, names)| names.clone())
    }

    /// What map parameter `i` of the routine being lowered can name in
    /// scene `s`: None where it is not known (any map of its tileset).
    pub(crate) fn param_names(&self, i: usize, s: usize) -> Option<&BTreeSet<MapName>> {
        self.param_maps.as_ref()?.get(&i)?.get(&s)
    }
}

/// What a task body shared by several call sites can name for each map
/// parameter: every site's names, each once.
pub(crate) fn join<'a>(
    sites: impl Iterator<Item = &'a [(usize, Vec<MapArg>)]>,
) -> Vec<(usize, Vec<MapArg>)> {
    let mut out: Vec<(usize, Vec<MapArg>)> = Vec::new();
    for site in sites {
        for (i, names) in site {
            let at = match out.iter().position(|(p, _)| p == i) {
                Some(at) => at,
                None => {
                    out.push((*i, Vec::new()));
                    out.len() - 1
                }
            };
            for n in names {
                if !out[at].1.contains(n) {
                    out[at].1.push(*n);
                }
            }
        }
    }
    out
}

/// Each routine's map parameters' names, by (callable, parameter index):
/// every call's arguments in every scene its caller runs in (`scenes`, in
/// `routine_ids`' order), settled as routine_scenes settles the scenes,
/// within as many rounds as routines, the call graph being acyclic.
pub(crate) fn routine_maps(
    m: &Model<'_>,
    code: &[ScriptCode],
    trails: usize,
    routine_ids: &[usize],
    scenes: &[Vec<usize>],
) -> HashMap<(usize, usize), Names> {
    let mut maps: HashMap<(usize, usize), Names> = HashMap::new();
    loop {
        let mut changed = false;
        for (i, c) in code.iter().enumerate() {
            let (from, caller) = if i < trails {
                (c.run_scenes.clone().unwrap_or_default(), None)
            } else {
                (scenes[i - trails].clone(), Some(routine_ids[i - trails]))
            };
            for call in &c.map_calls {
                for &s in &from {
                    for &(pi, arg) in &call.args {
                        let names: Vec<MapName> = match arg {
                            MapArg::Named(a) => vec![MapName::Map(a)],
                            MapArg::Shown => vec![own_map(m, s)],
                            MapArg::Any => vec![MapName::Any],
                            MapArg::Param(j) => match caller
                                .and_then(|r| maps.get(&(r, j)))
                                .and_then(|n| n.get(&s))
                            {
                                Some(n) => n.iter().copied().collect(),
                                None if caller.is_some() => Vec::new(),
                                None => vec![MapName::Any],
                            },
                        };
                        let set = maps
                            .entry((call.callee, pi))
                            .or_default()
                            .entry(s)
                            .or_default();
                        for n in names {
                            changed |= set.insert(n);
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    maps
}
