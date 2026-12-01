//! The scenes the code being lowered can run in, and what hangs on them:
//! a scene's own code runs in it; a kind's in every scene that holds or
//! spawns it (its slot groups' scenes); a K1 routine's in every scene its
//! callers run in (routines.rs). A `text` with no layer takes the running
//! scene's default (ldh-interp draw.rs ▸ text), a write opts its group in
//! to tearing by the running scene's `allow tear`, and a `ram` map's
//! shadow is loaded by the scenes naming or choosing it (patterns.md
//! Errata 23): what differs between those scenes, the ROM cannot follow, so it is refused by
//! name.

use ldh_ir::ast::{self, AssetData, AssetId, BuiltinValue, ExprKind, Layer, Name, Origin};
use ldh_ir::lir::ScriptOwner;

use crate::LowerError;
use crate::code::Lower;
use crate::map_args::{MapArg, MapName, own_map};
use crate::model::Model;
use crate::statics::Statics;

/// The scenes (walk order) code of `owner` can run in.
pub(crate) fn of_owner(statics: &Statics, owner: ScriptOwner) -> Vec<usize> {
    match owner {
        ScriptOwner::Scene(s) => vec![s],
        ScriptOwner::Kind(k) => {
            let mut v: Vec<usize> = statics
                .groups
                .iter()
                .filter(|g| g.kind == k)
                .flat_map(|g| g.scenes.iter().copied())
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        }
    }
}

/// The map asset scene `si` shows, if its `map` setting names one.
fn shown_by_scene(m: &Model<'_>, si: usize) -> Option<AssetId> {
    crate::scene_maps::named(m, si).map(|(a, _)| a)
}

/// How code reaches a map's cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    Read,
    Write,
}

/// What a map value in a read or write can name, by where it comes from
/// (at most one is set; none: a handle held in a place).
#[derive(Default)]
struct Handle {
    /// A named map.
    named: Option<AssetId>,
    /// A routine's parameter, by index.
    param: Option<usize>,
    /// A task's parameter: what its call sites pass.
    task: Option<Vec<MapArg>>,
    /// A scene's own map: `map` (None) or `Level.map` (that scene).
    own: Option<Option<usize>>,
}

impl Lower<'_> {
    /// The scenes the code being lowered can run in; None while a
    /// routine's callers are still being found (routines.rs), when nothing
    /// that hangs on them is kept.
    fn scene_decls(&self) -> Option<Vec<&ast::SceneDecl>> {
        let scenes = self.run_scenes.as_ref()?;
        Some(
            scenes
                .iter()
                .map(|&s| &self.m.p.scenes[self.m.scenes[s].index()])
                .collect(),
        )
    }

    fn scene_name(&self, s: usize) -> &str {
        &self.m.p.scenes[self.m.scenes[s].index()].name
    }

    /// The scenes the code can run in whose default text layer is the
    /// fixed layer (a `hud`'s): where a `text` with no layer goes to the
    /// window's map, the running scene's default (ldh-interp draw.rs ▸
    /// text), and the number of scenes it can run in. None while the
    /// scenes are unknown.
    pub(crate) fn fixed_default_scenes(&self) -> Option<(Vec<usize>, usize)> {
        let scenes = self.run_scenes.as_ref()?;
        let fixed = scenes
            .iter()
            .copied()
            .filter(|&s| {
                let d = &self.m.p.scenes[self.m.scenes[s].index()];
                ast::default_text_layer(&d.settings) == Layer::Fixed
            })
            .collect();
        Some((fixed, scenes.len()))
    }

    /// Whether every scene the code can run in is declared `allow tear`
    /// (false while they are unknown, or for none).
    pub(crate) fn every_scene_tears(&self) -> bool {
        self.scene_decls()
            .is_some_and(|s| !s.is_empty() && s.iter().all(|d| d.allow_tear))
    }

    /// Whether a write (`what`) opts its tick's group in to tearing: an
    /// enclosing `allow tear { }` block, else the running scene's `allow
    /// tear`, the same in every scene the code can run in, or refused by
    /// name.
    pub(crate) fn allow_tear(&self, what: &str, o: &Origin) -> Result<bool, LowerError> {
        let Some(scenes) = self.scene_decls() else {
            return Ok(false);
        };
        let every = self.every_scene_tears();
        // Inside an `allow tear { }` block (tear.rs), whatever the scenes.
        if self.tear_block(what, o, every)? {
            return Ok(true);
        }
        let allow = scenes.first().is_some_and(|s| s.allow_tear);
        if scenes.iter().any(|s| s.allow_tear != allow) {
            return Err(self.unsupported(
                &format!(
                    "a {what} in code that runs in scenes that differ in `allow tear` (the group's flag at run time)"
                ),
                o,
            ));
        }
        Ok(allow)
    }

    /// Whether map value `map` is a named map, which parameter of the
    /// routine being lowered it is, if one, and what the call site's
    /// arguments name for a task's parameter, if it is one (map_args.rs).
    fn handle_origin(&self, map: &ast::Expr) -> Handle {
        let mut h = Handle::default();
        match map.kind {
            ExprKind::Name(Name::Asset(a)) => h.named = Some(a),
            ExprKind::Name(Name::Param(i)) if self.routine.is_some() && self.tasks.is_empty() => {
                h.param = Some(i.index());
            }
            ExprKind::Name(Name::Param(i)) if !self.tasks.is_empty() => {
                h.task = Some(self.task_param_names(i.index()));
            }
            ExprKind::Name(Name::Builtin(BuiltinValue::Map)) => h.own = Some(None),
            ExprKind::SceneMap(s) => h.own = Some(Some(self.m.scene_ix(s))),
            _ => {}
        }
        h
    }

    /// The maps a handle can name in scene `s`, given
    /// [`Self::handle_origin`]'s answer.
    fn names_in(&self, h: &Handle, s: usize) -> Vec<MapName> {
        match h {
            Handle { named: Some(n), .. } => vec![MapName::Map(*n)],
            Handle { own: Some(of), .. } if of.is_none_or(|of| of == s) => vec![own_map(self.m, s)],
            Handle { param: Some(i), .. } => self
                .param_names(*i, s)
                .map_or_else(|| vec![MapName::Any], |n| n.iter().copied().collect()),
            Handle {
                task: Some(names), ..
            } => {
                let mut out: Vec<MapName> = Vec::new();
                for n in names {
                    let one = match n {
                        MapArg::Named(a) => MapName::Map(*a),
                        MapArg::Shown => own_map(self.m, s),
                        MapArg::Any | MapArg::Param(_) => MapName::Any,
                    };
                    if !out.contains(&one) {
                        out.push(one);
                    }
                }
                out
            }
            _ => vec![MapName::Any],
        }
    }

    /// Refuses a `what` (`settile`, `repaint`) of a map handle that can
    /// name a `ram` map no scene names: such a map has no shadow in the
    /// ROM (maps.rs ▸ `maps`), and the routine for a handle would write
    /// its ROM cells, where the interpreter writes its grid. A named map
    /// is refused as it always was (maps.rs ▸ `set_tile`).
    pub(crate) fn no_shadow_reach(
        &self,
        map: &ast::Expr,
        what: &str,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let Some(scenes) = self.run_scenes.as_ref() else {
            return Ok(());
        };
        let handle = self.handle_origin(map);
        let tileset = |a: AssetId| match self.m.p.assets.get(a.index()).map(|d| &d.data) {
            Some(AssetData::Map(d)) if d.storage.cells == ast::MapCells::Ram => Some(d.tileset),
            _ => None,
        };
        for &s in scenes {
            for name in self.names_in(&handle, s) {
                let reach = (0..self.m.p.assets.len() as u32).map(AssetId).find(|&a| {
                    let Some(ts) = tileset(a) else { return false };
                    !crate::scene_maps::ram_shown(self.m, a)
                        && match (name, &map.ty) {
                            (MapName::Map(n), _) => a == n,
                            (MapName::Chosen, _) => crate::scene_maps::choices(self.m, s)
                                .is_some_and(|c| c.contains(&a)),
                            (MapName::Any, ast::Type::Map(t)) => ts == *t,
                            (MapName::Any, _) => true,
                        }
                });
                if let Some(a) = reach {
                    // A scene may choose it and still give it no shadow.
                    let chosen = (0..self.m.scenes.len()).any(|s| {
                        crate::scene_maps::choices(self.m, s).is_some_and(|c| c.contains(&a))
                    });
                    let none = if chosen { "names" } else { "shows" };
                    return Err(self.unsupported(
                        &format!(
                            "a `{what}` of a map handle that can name `ram` map `{}`, which no scene {none} (it has no shadow)",
                            self.m.p.assets[a.index()].name
                        ),
                        o,
                    ));
                }
            }
        }
        Ok(())
    }

    /// Refuses a `what` (`props_at`, `tile_at`, `settile`) of map `map`
    /// from code that can run in a scene that does not show a `ram` map
    /// the handle can name there: the ROM's rows of a `ram` map are its
    /// shadow, which only a scene naming or choosing it loads. A map one
    /// scene shows has it in that scene's arm of the union, which another
    /// scene's memory overlays (review rv126 F1); a shared one's holds what
    /// the last showing scene wrote, where the interpreter reads the data. A
    /// choosing scene loads every option's, so it reads any of them, but
    /// writes only the one it chose, through its own `map`: a write of
    /// another would be queued to the screen, where the interpreter queues
    /// none. A routine's map parameter names, in each scene, the maps its
    /// callers pass there (map_args.rs; question 725 (b)); any other handle
    /// held in a place can name any shadowed map of its tileset (any at all
    /// for a bare `map`).
    pub(crate) fn ram_map_reach(
        &self,
        map: &ast::Expr,
        what: &str,
        access: Access,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let Some(scenes) = self.run_scenes.as_ref() else {
            return Ok(());
        };
        let tileset = |a: AssetId| match self.m.p.assets.get(a.index()).map(|d| &d.data) {
            Some(AssetData::Map(d)) => Some(d.tileset),
            _ => None,
        };
        let handle = self.handle_origin(map);
        // The shown `ram` maps a handle that can name `n` may be, in one
        // scene; the chosen one is loaded, so none that need be asked.
        let candidates = |n: MapName| {
            (0..self.m.p.assets.len() as u32)
                .map(AssetId)
                .filter(|&a| crate::scene_maps::ram_shown(self.m, a))
                .filter(move |&a| match (n, &map.ty) {
                    (MapName::Map(n), _) => a == n,
                    (MapName::Chosen, _) => false,
                    (MapName::Any, ast::Type::Map(ts)) => tileset(a) == Some(*ts),
                    (MapName::Any, _) => true,
                })
        };
        for &s in scenes {
            let names = self.names_in(&handle, s);
            let choices = crate::scene_maps::choices(self.m, s).unwrap_or_default();
            let away = names.into_iter().flat_map(candidates).find(|&a| {
                let loaded = shown_by_scene(self.m, s) == Some(a)
                    || (access == Access::Read && choices.contains(&a));
                !loaded
            });
            let Some(a) = away else { continue };
            let name = &self.m.p.assets[a.index()].name;
            let through = if handle.named.is_some() {
                String::new()
            } else {
                " (through a map value that can name it)".to_owned()
            };
            let why = if choices.contains(&a) {
                "which may have chosen another map (a choosing scene writes only through its `map`)"
            } else {
                "which does not show it (only a scene showing it loads its shadow)"
            };
            return Err(self.unsupported(
                &format!(
                    "a `{what}` of `ram` map `{name}`{through} from code that can run in scene `{}`, {why}",
                    self.scene_name(s)
                ),
                o,
            ));
        }
        Ok(())
    }
}
