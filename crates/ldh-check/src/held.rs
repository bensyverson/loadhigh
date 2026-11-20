//! What each scene can hold, for D-SCENE-NOT-CURRENT (scene_current.rs),
//! the sprite cycle's rules (sprites_cycle.rs) and W-PARTS-SHARED
//! (parts_shared.rs): ldh-ir spawns.rs's walk over the typed AST, the one
//! W-KIND-NEVER-SPAWNED and the lowering's slot groups read (leaf wENkWA;
//! it was a walk of its own over the CST, which missed a `map LEVELS[i]`'s
//! legends, a default's spawns and the kinds of pools passed to a callee
//! that fills them). "Can hold" is capacity (rulings ▸ Thirty-eighth round
//! 2, question 106): the kinds the scene's start and code can spawn, its
//! map's legends', and, transitively, what those actors' code spawns,
//! through every call and every default. These rules run on the typed AST
//! of every program, a refused one's too, whose tree may lack the part
//! that spawns a kind, so a rule can be missed there, never fired falsely.

use std::collections::{BTreeSet, HashMap};

use ldh_ir::ast::{Link, Program, SceneId};
use ldh_ir::spawns::{Filled, Spawns};

/// The typed AST's scenes, kinds, pools and sprites by name, and its
/// spawn walk.
pub(crate) struct Held<'t> {
    typed: &'t Program,
    spawns: Spawns<'t>,
    scenes: HashMap<&'t str, SceneId>,
    sprites: HashMap<&'t str, &'t str>,
    capacities: HashMap<&'t str, u64>,
}

/// What one scene can hold, by name.
#[derive(Default)]
pub(crate) struct SceneHold<'t> {
    /// Every kind an actor of which can be live in the scene.
    pub kinds: BTreeSet<&'t str>,
    /// The declared pools that can hold members there: those a spawn it
    /// reaches names, and those it passes to a callee that spawns into
    /// them. A scene starts with its pools empty (04 §3, phase 5).
    pub pools: BTreeSet<&'t str>,
    /// The kinds whose single slot a spawn naming no pool fills there,
    /// a pooled kind's included (question 632 (a)).
    pub singles: BTreeSet<&'t str>,
}

impl<'t> Held<'t> {
    pub fn new(typed: &'t Program) -> Self {
        let scenes = typed
            .scenes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.as_str(), SceneId(i as u32)))
            .collect();
        let sprites = typed
            .kinds
            .iter()
            .filter_map(|k| {
                let sprite = typed.assets.get(k.sprite?.index())?;
                Some((k.name.as_str(), sprite.name.as_str()))
            })
            .collect();
        let capacities = typed
            .pools
            .iter()
            .map(|p| (p.name.as_str(), u64::from(p.capacity)))
            .collect();
        Held {
            typed,
            spawns: Spawns::new(typed),
            scenes,
            sprites,
            capacities,
        }
    }

    /// What scene `name` can hold; nothing for a scene the typed AST lacks.
    pub fn scene(&self, name: &str) -> SceneHold<'t> {
        let Some(&id) = self.scenes.get(name) else {
            return SceneHold::default();
        };
        let t = self.typed;
        let mut out = SceneHold::default();
        for s in self.spawns.scene(id) {
            out.kinds.insert(t.kinds[s.kind.index()].name.as_str());
            match s.filled {
                Filled::Pool(p) | Filled::Passed(p) => {
                    out.pools.insert(t.pools[p.index()].name.as_str());
                }
                Filled::Single => {
                    out.singles.insert(t.kinds[s.kind.index()].name.as_str());
                }
                // The pool its caller passed, counted there as `Passed`.
                Filled::Param => {}
            }
        }
        out
    }

    /// By kind name: the scenes, in declaration order, where an actor of
    /// it can be live.
    pub fn live(&self) -> HashMap<&'t str, Vec<&'t str>> {
        let t = self.typed;
        let mut scenes: Vec<(usize, &ldh_ir::ast::SceneDecl)> = t
            .scenes
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.origin.link, Link::Cst(_)))
            .collect();
        // The typed AST lists scenes by name (project/gotchas.md).
        scenes.sort_by_key(|(_, s)| (s.origin.file.0, s.origin.span.start));
        let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
        for (i, s) in scenes {
            let mut kinds: Vec<_> = self.spawns.scene(SceneId(i as u32));
            kinds.sort_by_key(|x| x.kind);
            kinds.dedup_by_key(|x| x.kind);
            for k in kinds {
                out.entry(t.kinds[k.kind.index()].name.as_str())
                    .or_default()
                    .push(s.name.as_str());
            }
        }
        out
    }

    /// Kind `kind`'s sprite, by name, where it shows one.
    pub fn sprite_of(&self, kind: &str) -> Option<&'t str> {
        self.sprites.get(kind).copied()
    }

    /// Pool `pool`'s capacity.
    pub fn capacity(&self, pool: &str) -> Option<u64> {
        self.capacities.get(pool).copied()
    }
}
