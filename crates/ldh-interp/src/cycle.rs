//! `sprites cycle`'s order (04 §7 ▸ Sprites; 05-kernel-shmup ▸ Sprite
//! cycling, "sweep and reverse"): [`Cycle`], the scene's four-number state
//! and the rule, which reproduces scripts/sprite_cycle_sim.py's
//! `Cycle.order` (tests/it/sprite_cycle.rs); and [`step`], phase 6's run of
//! it over the tick's visible actors, whose order oam.rs's table writes.
//!
//! The cycled actors' **ordinals** are the places of their slots in the
//! scene's walk (model.rs ▸ groups: kinds in declaration order, each
//! kind's pools and then its single slot, slots in index order, over the
//! groups the scene can hold), counting every slot of every kind that
//! declares a sprite and is not kept, live or not, so Q is fixed at
//! compile time; the ROM's walk (ldh-lower sprite_cycle.rs, ldh-gb
//! sprites.rs) numbers them alike. An actor not visible this tick is a
//! dead ordinal.

use ldh_ir::ast::PoolId;
use ldh_ir::spawns::Filled;

use crate::memory::World;
use crate::model::Model;

/// A scene's cycle state, reset at each scene start (04 §7 ▸ Sprites).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cycle {
    /// Q, the ordinals, and D, the step: fixed for a scene.
    q: usize,
    d: usize,
    /// The anchor, the cut, how far the sweep has come, and whether the
    /// next tick writes in reverse.
    a: usize,
    c: usize,
    dist: usize,
    back: bool,
}

impl Cycle {
    /// The state at a scene's start, for a walk of `q` ordinals.
    pub fn new(q: usize) -> Cycle {
        Cycle {
            q,
            d: ldh_ir::lir::cycle_step(q),
            a: 0,
            c: 0,
            dist: 0,
            back: false,
        }
    }

    /// D: the largest step of 8 or less sharing no factor with Q, so the
    /// anchor visits every ordinal (ldh-ir lir ▸ `cycle_step`).
    pub fn step(&self) -> usize {
        self.d
    }

    /// The anchor, the cut, the flag and the distance, as the model's
    /// `state()` gives them.
    pub fn state(&self) -> [usize; 4] {
        [self.a, self.c, usize::from(self.back), self.dist]
    }

    /// The ordinals placed this tick after the kept actors, in table
    /// order, for a table of `table` objects, the kept actors' `kept`
    /// objects, and each ordinal's visible actor's objects (None for a
    /// dead ordinal); None when the kept actors overflow the table, which
    /// is then empty and the state unchanged (the checker refuses such a
    /// keep, D-CYCLE-KEEP-OVER). Advances the state.
    pub fn order(
        &mut self,
        table: usize,
        kept: usize,
        objects: &[Option<usize>],
    ) -> Option<Vec<usize>> {
        let room = table.checked_sub(kept)?;
        if self.q == 0 {
            return Some(Vec::new());
        }
        let (mut placed, mut left, mut v) = (Vec::new(), room, self.q);
        for i in 0..self.q {
            let o = (self.c + i) % self.q;
            // A dead slot, or an actor no tick can place (the checker's
            // D-CYCLE-ACTOR-TOO-BIG), is passed over.
            let Some(n) = objects.get(o).copied().flatten().filter(|&n| n <= room) else {
                continue;
            };
            if n > left {
                v = i;
                break;
            }
            placed.push(o);
            left -= n;
        }
        if !self.back {
            self.c = (self.c + self.d) % self.q;
            self.dist += self.d;
            self.back = true;
            return Some(placed);
        }
        self.dist += v;
        if self.dist >= self.q {
            self.a = (self.a + self.d) % self.q;
            self.c = self.a;
            self.dist = 0;
        } else {
            self.c = (self.c + v) % self.q;
        }
        self.back = false;
        placed.reverse();
        Some(placed)
    }
}

/// The current scene's cycle as phase 6 last ran it: its state, and the
/// actors it placed, as (group, slot) in table order, the kept first;
/// `placed` is None before the scene's first phase 6, and for a scene
/// with no `sprites cycle`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cycling {
    pub cycle: Option<Cycle>,
    pub placed: Option<Vec<(usize, usize)>>,
    /// The scene's walk, fixed at its start: the kept kinds, and each
    /// group's first ordinal ([`ordinals`]).
    kept: Vec<usize>,
    firsts: Vec<Option<usize>>,
}

/// The kinds a scene keeps, if it cycles: by model.rs's kind index.
pub fn kept_kinds(model: &Model<'_>, scene: usize) -> Option<Vec<usize>> {
    model.typed.scenes[scene]
        .settings
        .iter()
        .find_map(|s| match s {
            ldh_ir::ast::SceneSetting::SpritesCycle { keep } => {
                Some(keep.iter().map(|k| k.index()).collect())
            }
            _ => None,
        })
}

/// Each group's first ordinal in scene `scene`'s walk, None for a group
/// that is not cycled there (a kept kind's, one that draws no sprite, or
/// one the scene cannot hold), and Q.
pub fn ordinals(model: &Model<'_>, scene: usize, kept: &[usize]) -> (Vec<Option<usize>>, usize) {
    let held = held_groups(model, scene);
    let mut q = 0;
    let firsts = model
        .groups
        .iter()
        .map(|g| {
            let cycled = model.kinds[g.kind].sprite.is_some()
                && !kept.contains(&g.kind)
                && held.contains(&(g.kind, g.pool_id));
            cycled.then(|| {
                let first = q;
                q += g.capacity;
                first
            })
        })
        .collect();
    (firsts, q)
}

/// The groups scene `scene` can hold, as (kind, pool): those its code or
/// its map's legend can spawn into (ldh-ir spawns.rs ▸ `scene_spawns`),
/// keyed as ldh-lower's slot groups are (slot_groups.rs ▸ groups), so a
/// scene's walk is the ROM's `Scene::groups`.
fn held_groups(model: &Model<'_>, scene: usize) -> Vec<(usize, Option<PoolId>)> {
    let id = ldh_ir::ast::SceneId(scene as u32);
    ldh_ir::spawns::scene_spawns(model.typed, id)
        .into_iter()
        .filter_map(|s| match s.filled {
            Filled::Pool(p) => Some((s.kind.index(), Some(p))),
            Filled::Single | Filled::Param => Some((s.kind.index(), None)),
            Filled::Passed(_) => None,
        })
        .collect()
}

/// The cycle a scene starts with: None for a scene with no `sprites cycle`.
pub fn start(model: &Model<'_>, scene: usize) -> Cycling {
    let Some(kept) = kept_kinds(model, scene) else {
        return Cycling::default();
    };
    let (firsts, q) = ordinals(model, scene, &kept);
    Cycling {
        cycle: Some(Cycle::new(q)),
        placed: None,
        kept,
        firsts,
    }
}

/// Phase 6's cycle step, after the animation step: the tick's visible
/// actors, as the sheets the placement carries draw them, ordered by the
/// rule. A run whose host gave no sheets (no `--shot`) draws nothing, so
/// its cycle does not move.
pub fn step(model: &Model<'_>, world: &mut World<'_>) {
    let Some(mut cycle) = world.cycling.cycle.take() else {
        return;
    };
    if world.placement.sheets.is_empty() && world.placement.parts.is_empty() {
        world.cycling.cycle = Some(cycle);
        return;
    }
    let seen = crate::oam::visible(model, world, &world.placement.sheets);
    let placed = arrange(model, world, &mut cycle, &seen);
    world.cycling.cycle = Some(cycle);
    world.cycling.placed = Some(placed);
}

/// The actors `seen` (this tick's visible ones, in the walk's order)
/// placed by `cycle`, as (group, slot) in table order: the kept kinds'
/// first, then the rule's; none when the kept overflow the table.
/// Advances `cycle`.
pub fn arrange(
    model: &Model<'_>,
    world: &World<'_>,
    cycle: &mut Cycle,
    seen: &[crate::oam::Seen],
) -> Vec<(usize, usize)> {
    let Cycling { kept, firsts, .. } = &world.cycling;
    let q = cycle.q;
    let table = usize::from(model.profile().oam.sprites);
    let mut kept_objects = 0;
    let mut out = Vec::new();
    let mut objects = vec![None; q];
    for s in seen {
        match firsts[s.group] {
            Some(first) => objects[first + s.slot] = Some(s.objects),
            None if kept.contains(&world.groups[s.group].kind) => {
                kept_objects += s.objects;
                out.push((s.group, s.slot));
            }
            None => {}
        }
    }
    match cycle.order(table, kept_objects, &objects) {
        Some(ords) => {
            out.extend(ords.into_iter().map(|o| slot_of(firsts, o)));
            out
        }
        None => Vec::new(),
    }
}

/// The (group, slot) ordinal `o` names.
fn slot_of(firsts: &[Option<usize>], o: usize) -> (usize, usize) {
    firsts
        .iter()
        .enumerate()
        .filter_map(|(g, f)| f.filter(|&f| f <= o).map(|f| (g, o - f)))
        .next_back()
        .expect("an ordinal past the walk")
}
