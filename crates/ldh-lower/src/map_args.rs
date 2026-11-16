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

/// What one map parameter can name, by scene (walk order): a map, or any
/// of its tileset (None).
pub(crate) type Names = BTreeMap<usize, BTreeSet<Option<AssetId>>>;

/// Whether a value of type `t` is a map.
fn is_map(t: &ast::Type) -> bool {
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
            .map(|(i, (_, a))| {
                let names = match a {
                    Arg::Value(e) => self.map_arg(e),
                    Arg::Inout(_) => MapArg::Any,
                };
                (i, names)
            })
            .collect();
        if !args.is_empty() {
            self.map_calls.push(MapCall { callee, args });
        }
    }

    fn map_arg(&self, e: &ast::Expr) -> MapArg {
        match &e.kind {
            ExprKind::Name(Name::Asset(a)) => MapArg::Named(*a),
            ExprKind::Name(Name::Builtin(BuiltinValue::Map)) => MapArg::Shown,
            ExprKind::SceneMap(s) => match crate::scene_maps::named(self.m, self.m.scene_ix(*s)) {
                Some((a, _)) => MapArg::Named(a),
                None => MapArg::Any,
            },
            // A routine's own parameter; a task's (inlined in a trail's
            // code) is not followed.
            ExprKind::Name(Name::Param(i)) if self.routine.is_some() && self.tasks.is_empty() => {
                MapArg::Param(i.index())
            }
            _ => MapArg::Any,
        }
    }

    /// What map parameter `i` of the routine being lowered can name in
    /// scene `s`: None where it is not known (any map of its tileset).
    pub(crate) fn param_names(&self, i: usize, s: usize) -> Option<&BTreeSet<Option<AssetId>>> {
        self.param_maps.as_ref()?.get(&i)?.get(&s)
    }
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
                        let names: Vec<Option<AssetId>> = match arg {
                            MapArg::Named(a) => vec![Some(a)],
                            MapArg::Shown => {
                                vec![crate::scene_maps::named(m, s).map(|(a, _)| a)]
                            }
                            MapArg::Any => vec![None],
                            MapArg::Param(j) => match caller
                                .and_then(|r| maps.get(&(r, j)))
                                .and_then(|n| n.get(&s))
                            {
                                Some(n) => n.iter().copied().collect(),
                                None if caller.is_some() => Vec::new(),
                                None => vec![None],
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
