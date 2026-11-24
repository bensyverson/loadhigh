//! Owners' lives: an owner's start, spawn at the statement, kill, `for`
//! over a pool, and phase 5 (kills, then spawns go live, then `goto`; 04 ▸
//! 3 ▸ Lifecycle).

use std::collections::BTreeMap;

use ldh_ir::ast::{self, ForSource};

use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::{Actor, Group, OwnerId, OwnerState, TrailSlot, World};
use crate::model::{Model, OwnerDef, Trigger};
use crate::trail::{Env, ForOver, Frame, Key, Stmts, Trail};
use crate::value::{ActorRef, Val};

impl<'a> Exec<'_, 'a> {
    /// Sets the fields of `owner`, whose state starts with none, each to
    /// its default, else its type's (start.rs), in declaration order. A default runs
    /// with `owner` as its owner, so a field it names (and `self`) is the
    /// new owner's, never the spawner's; a field below it has no value yet.
    /// A default that kills the new owner (`x: u8 = zap(self)`, a proc that
    /// kills its argument) ends the defaults: that field and every one below
    /// it keep their zero, since a slot killed this tick runs nothing more
    /// (04 ▸ 3; rulings ▸ Fifty-third round 4), and the spawn goes on.
    pub fn start_fields(&mut self, owner: OwnerId, def: &OwnerDef<'a>) -> R<()> {
        let mut exec = Exec {
            model: self.model,
            world: &mut *self.world,
            owner,
            label: None,
            running: crate::exec::Running::Trail,
            tear: self.tear,
        };
        let mut killed = false;
        for f in &def.fields {
            let v = if killed {
                f.storage.zero()
            } else {
                match exec.start_of(f) {
                    Err(Fault::Stopped(_)) if exec.world.killed(owner) => {
                        killed = true;
                        f.storage.zero()
                    }
                    v => v.map_err(Fault::outside_trail)?,
                }
            };
            // A default whose call killed the new owner without stopping
            // (through an `emit`'s handler, which a killed slot's later
            // defaults must not follow) ends them the same way.
            killed |= exec.world.killed(owner);
            if let Some(o) = exec.world.owner_mut(owner) {
                o.fields.push(v);
            }
        }
        Ok(())
    }

    /// `spawn K(args) [in pool]`: the lowest free slot is reserved now,
    /// its fields set, defaults then arguments; None when the pool is full
    /// (04 ▸ 3, spawn at the statement). Weighed for the frames a default
    /// or an argument that calls a spawning proc stacks (depth.rs).
    pub fn spawn(
        &mut self,
        s: &'a ast::Spawn,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Option<ActorRef>> {
        self.deeper(crate::depth::SPAWN_WEIGHT, at)?;
        let out = self.spawn_in(s, env, base, at);
        self.shallower(crate::depth::SPAWN_WEIGHT);
        out
    }

    fn spawn_in(
        &mut self,
        s: &'a ast::Spawn,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Option<ActorRef>> {
        // The member the spawner's code runs as, which this spawn, or a
        // spawn its new member's defaults make, may replace (replaced.rs).
        let me = crate::replaced::incarnation(self.world, self.owner);
        let g = self.spawn_group(s, env, base, at)?;
        let free = self.world.groups[g].slots.iter().position(Option::is_none);
        let taken = match free {
            Some(slot) => Some(slot),
            None => self.recycle(g, at)?,
        };
        let Some(slot) = taken else {
            return Ok(None);
        };
        let def = &self.model.kinds[self.model.groups[g].kind];
        // The slot is reserved before the defaults run, so they run in it.
        self.world.groups[g].slots[slot] = Some(Actor {
            state: start_state(def, Vec::new()),
            live: false,
            killed: false,
        });
        let id = OwnerId::Actor { group: g, slot };
        self.start_fields(id, def)?;
        for a in &s.args {
            // A stop here would leave the slot half made, reserved but in
            // no walk order: kept the Unsupported it was. A spawner that
            // was replaced, by this spawn or by one its defaults made,
            // reads its own old fields (replaced.rs).
            let back = crate::replaced::swap_in_displaced(self.world, self.owner, me);
            let v = self.value(&a.value, env, base);
            if back {
                crate::replaced::swap_out(self.world, self.owner, me);
            }
            let v = v.map_err(Fault::outside_trail)?;
            let field = match s.kind {
                ast::Spawned::Kind(_) => def.position(a.field),
                // A protocol's field, wherever the passed pool's kind
                // declares it.
                ast::Spawned::Protocol(p) => {
                    let ty = ast::Type::Protocol(p);
                    self.actor_field_name(&ty, a.field)
                        .and_then(|n| def.field(n))
                        .ok_or_else(|| Unsupported::new("an actor field", at))?
                }
            };
            let place = crate::place::PlaceRef {
                root: crate::place::Root::Field(id, field),
                path: Vec::new(),
            };
            self.write(&place, v, env, at)?;
        }
        self.world.spawn_order.push((g, slot));
        // The spawner was the member replaced: its trail stops at this
        // statement, the rest of it unrun (an assignment of the spawn's
        // reference included), as a call that stops its caller's trail
        // does, its `finally` bodies with its old fields.
        if crate::replaced::swap_in_displaced(self.world, self.owner, me) {
            return Err(Fault::Stopped(at.to_owned()));
        }
        Ok(Some(self.world.reference(g, slot)))
    }

    /// The walk group spawn `s` reserves in: its kind's single slot, a
    /// declared pool's, or the pool its pool parameter was passed (03 ▸
    /// Pool parameters), which must hold the kind a kind's spawn names.
    fn spawn_group(&mut self, s: &'a ast::Spawn, env: &mut Env, base: usize, at: &str) -> R<usize> {
        let pool = match s.into {
            ast::SpawnTarget::Single => None,
            ast::SpawnTarget::Pool(p) => Some(self.pool_group(p, at)?),
            ast::SpawnTarget::Param(ix) => {
                let key = crate::trail::Key::Param(ix);
                match env.find(key, base).map(|i| &env.slots[i].1) {
                    Some(Val::Pool(g)) => Some(*g),
                    _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
                }
            }
        };
        let g = match (s.kind, pool) {
            (ast::Spawned::Kind(k), None) => self.model.group(k.index(), None),
            (ast::Spawned::Kind(k), Some(g)) => {
                Some(g).filter(|&g| self.model.groups[g].kind == k.index())
            }
            (ast::Spawned::Protocol(_), g) => g,
        };
        g.ok_or_else(|| Unsupported::new("a pool of that kind", at).into())
    }

    /// The walk group of declared pool `p`.
    pub(crate) fn pool_group(&self, p: ast::PoolId, at: &str) -> R<usize> {
        self.model
            .groups
            .iter()
            .position(|g| g.pool_id == Some(p))
            .ok_or_else(|| Unsupported::new("a pool", at).into())
    }

    /// Marks an actor killed this tick; phase 5 frees it (04 ▸ 3).
    pub fn kill(&mut self, id: OwnerId) {
        if let OwnerId::Actor { group, slot } = id
            && let Some(a) = self.world.groups[group].slots[slot].as_mut()
        {
            a.killed = true;
        }
    }

    /// `for x in pool`, `for i in a..b` or `for x in array` (or ring): the values
    /// taken at loop entry (04 ▸ 3, kill during iteration).
    #[inline(never)]
    pub(crate) fn for_loop(
        &mut self,
        st: &'a ast::Stmt,
        source: &'a ForSource,
        body: Stmts<'a>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        let (binder, items, over) = match source {
            ForSource::Range {
                binder,
                from,
                to,
                inclusive,
            } => {
                let lo = self.value(from, env, base)?;
                let hi = self.value(to, env, base)?;
                // The bounds meet in one type in the typed AST (rulings ▸
                // Fifty-second round 4: a range's bounds follow rule 2),
                // which is the binder's.
                let (Val::Num(a), Val::Num(z)) = (&lo, &hi) else {
                    return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                };
                if a.ty() != z.ty() {
                    return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                }
                let (next, last, ty) = (a.raw(), z.raw(), a.ty());
                let end = last
                    .checked_add(i64::from(*inclusive))
                    .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at))?;
                return Ok(Flow::Push(Frame::Range {
                    binder: Key::Local(binder.slot),
                    next,
                    end,
                    ty,
                    body,
                    env_len: env.slots.len(),
                }));
            }
            ForSource::Pool { index, item, pool } => {
                // A declared pool, or the pool a pool parameter was passed.
                let Val::Pool(g) = self.value(pool, env, base)? else {
                    return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                };
                // `i` counts the slots, a `u8` up to 256 of them (the
                // elaborator's flow.rs ▸ for_source: a pool's `Index`).
                let over = match index {
                    Some(b) => {
                        let s = if self.world.groups[g].slots.len() <= 256 {
                            ldh_tables::Scalar::U8
                        } else {
                            ldh_tables::Scalar::U16
                        };
                        ForOver::PoolSlots(Key::Local(b.slot), s)
                    }
                    None => ForOver::Pool,
                };
                (item, self.group_members(g), over)
            }
            ForSource::Elements {
                index,
                item,
                source,
            } => {
                // The index is `arr.Index`'s integer, a `u8` for up to 256
                // elements (the elaborator's flow.rs ▸ pair_index); a ring's
                // counts by its capacity, and its items are walked oldest to
                // newest (rulings ▸ Ninety-second round 8, question 601).
                let (items, len) = match self.value(source, env, base)? {
                    Val::Array(items) => {
                        let len = items.len();
                        (items, len)
                    }
                    Val::Ring(items) => match source.ty {
                        ast::Type::Ring(_, capacity) => (items, capacity as usize),
                        _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
                    },
                    _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
                };
                let s = if len <= 256 {
                    ldh_tables::Scalar::U8
                } else {
                    ldh_tables::Scalar::U16
                };
                let index = index.map(|b| (Key::Local(b.slot), s));
                (item, items, ForOver::Array(index))
            }
            ForSource::Table { row, item, table } => {
                let Val::Array(items) = self.table(*table, at)? else {
                    return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                };
                let s = crate::table::row_scalar(self.model.typed, *table);
                let row = row.map(|b| (Key::Local(b.slot), s));
                (item, items, ForOver::Table(row))
            }
            ForSource::Protocol { item, protocol } => {
                (item, self.conformers(*protocol), ForOver::Pool)
            }
        };
        Ok(Flow::Push(Frame::For {
            binder: Key::Local(binder.slot),
            items,
            over,
            next: 0,
            body,
            env_len: env.slots.len(),
        }))
    }
}

/// An owner's trails and timers as it starts: handlers idle, the main
/// script not yet run, `when` edges false, `every N` counting down (04 ▸
/// 3).
pub fn start_state<'a>(def: &OwnerDef<'a>, fields: Vec<Val>) -> OwnerState<'a> {
    let n = def.handlers.len();
    OwnerState {
        fields,
        handlers: (0..n).map(|_| TrailSlot::Idle).collect(),
        main: if def.script.is_empty() {
            TrailSlot::Idle
        } else {
            TrailSlot::Active(Trail::new(def.script, Vec::new()))
        },
        edges: vec![false; n],
        // `every N` first fires N ticks after the owner's first tick; phase
        // 2 counts down from that first tick, so it starts one higher.
        every: def
            .handlers
            .iter()
            .map(|h| match h.trigger {
                Trigger::Every(k) => u64::from(k) + 1,
                _ => 0,
            })
            .collect(),
        every_due: vec![false; n],
        at: BTreeMap::new(),
        anim_t: 0,
    }
}

/// Empty groups for a scene's start: its pools empty, generations from 0.
pub fn empty_groups<'a>(model: &Model<'a>) -> Vec<Group<'a>> {
    model
        .groups
        .iter()
        .map(|g| Group {
            slots: (0..g.capacity).map(|_| None).collect(),
            generations: vec![0; g.capacity],
            kind: g.kind,
            pool: g.pool_id,
        })
        .collect()
}

/// Starts scene `index`: its pools empty, no suspension, then its fields
/// at their defaults (04 ▸ 3 ▸ Lifecycle). The pools are emptied first, so
/// a default sees none of the old scene's actors, and an actor a default
/// spawns is the new scene's (review rv25 F6).
pub fn start_scene<'a>(model: &Model<'a>, world: &mut World<'a>, index: usize) -> R<()> {
    let def = &model.scenes[index];
    // The old scene's actors end here, so a reference to one kept in a
    // `var` reads `none` from now on (03 ▸ Optional references), though
    // this start counts the slots' generations from 0 again.
    world.epoch = world.epoch.wrapping_add(1);
    world.groups = empty_groups(model);
    world.spawn_order.clear();
    world.suspension = None;
    world.cut = None;
    // A fade-in belongs to the scene a cut's `goto` handed it to (04 §7 ▸
    // A `goto` in a cut body), so a later start drops it (review rv97 F3);
    // cut.rs hands it on after this start.
    world.fade_in = None;
    // The new scene's, with no fields yet, while its defaults are computed,
    // so a default cannot read the old scene's fields.
    world.scene = start_state(def, Vec::new());
    world.scene_index = index;
    crate::canvas::scene_start(model, world, index);
    // A `ram` map's shadow is the showing scene's, loaded again at every
    // start (04 §7 ▸ A scene resets itself at every start).
    world.maps = vec![None; model.typed.assets.len()];
    // An `edits` map's log outlives the scene (edits.rs).
    crate::edits::restore(model, world);
    world.scene_map = None;
    world.stream = None;
    world.camera = crate::view::origin();
    // A scene's palettes start as the identity (04 §7 ▸ The background's
    // palette), and an `await fade`'s shifts with them (question 496).
    world.screen.shift = 0;
    world.bg_pal = None;
    Exec {
        model,
        world: &mut *world,
        owner: OwnerId::Scene,
        label: None,
        running: crate::exec::Running::Trail,
        tear: crate::trail::Opted::default(),
    }
    .start_fields(OwnerId::Scene, def)?;
    crate::assets::start_settings(model, world, index)?;
    // The scene's tile animation waits for its first tick (animtiles.rs).
    crate::animtiles::scene_start(model, world);
    Ok(())
}

/// Aborts `owner`'s trails: each one's `finally` bodies run, innermost
/// first, handlers in declaration order then the main script (04 ▸ 3 ▸
/// Lifecycle; the order between trails is open question 243).
pub(crate) fn abort_trails<'a>(model: &Model<'a>, world: &mut World<'a>, owner: OwnerId) -> R<()> {
    let Some(state) = world.owner_mut(owner) else {
        return Ok(());
    };
    let mut trails: Vec<Trail<'a>> = Vec::new();
    for slot in state
        .handlers
        .iter_mut()
        .chain(std::iter::once(&mut state.main))
    {
        // A trail running up the stack keeps its mark: it dies when it
        // regains control (replaced.rs).
        if matches!(slot, TrailSlot::Active(_))
            && let TrailSlot::Active(t) = std::mem::replace(slot, TrailSlot::Idle)
        {
            trails.push(t);
        }
    }
    for mut t in trails {
        let mut exec = Exec {
            model,
            world: &mut *world,
            owner,
            label: None,
            running: crate::exec::Running::Trail,
            tear: crate::trail::Opted::default(),
        };
        // The slot's death or the scene change ends any suspension here.
        exec.abort(&mut t.frames, &mut t.env, 0)?;
    }
    Ok(())
}

/// Frees slot `s` of group `g`: its generation bumped, out of the walk's
/// spawn order, and a suspension it issued ended (04 ▸ 5; rulings ▸
/// Fourteenth round 4).
pub(crate) fn free_slot(world: &mut World<'_>, g: usize, s: usize) {
    world.groups[g].slots[s] = None;
    world.groups[g].generations[s] = world.groups[g].generations[s].wrapping_add(1);
    world.spawn_order.retain(|&x| x != (g, s));
    if world
        .suspension
        .as_ref()
        .is_some_and(|x| x.issuer.0 == OwnerId::Actor { group: g, slot: s })
    {
        world.suspension = None;
    }
}

/// Phase 5: kills apply first (slots freed, generations bumped, a dead
/// issuer's suspension ended), then this tick's spawns go live, then a
/// `goto` starts its scene (04 ▸ 3, 04 ▸ 5).
pub fn phase5<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    // The camera streamer's despawns are kills (stream.rs).
    crate::stream::despawn(model, world);
    for g in 0..world.groups.len() {
        for s in 0..world.groups[g].slots.len() {
            if world.groups[g].slots[s].as_ref().is_some_and(|a| a.killed) {
                // A killed actor's trails are aborted as it is freed (open
                // question 243).
                crate::stream::freed(world, g, s);
                abort_trails(model, world, OwnerId::Actor { group: g, slot: s })?;
                free_slot(world, g, s);
            }
        }
    }
    crate::stream::advance(model, world)?;
    for g in &mut world.groups {
        for a in g.slots.iter_mut().flatten() {
            a.live = true;
        }
    }
    crate::change::phase5(world);
    if let Some((scene, seamless)) = world.goto.take() {
        goto_now(model, world, scene, seamless)?;
        // The new scene's canvases first trickle in its first tick, not in
        // this one's phase 6 (04 §7 ▸ Canvases; review rv263 F2). A cut
        // body's `goto` runs between ticks, so its next tick is the first.
        world.canvas_held = true;
        // This tick's phase 6 steps the old scene's tile animation
        // (animtiles.rs).
        world.anim.started_in_phase5();
    }
    Ok(())
}

/// A `goto`'s scene change, made in phase 5 or between ticks by a cut's
/// body (cut.rs).
pub fn goto_now<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
    scene: usize,
    seamless: bool,
) -> R<()> {
    {
        // The old scene's live trails are aborted now, their `finally`
        // bodies run in this tick (04 ▸ 3 ▸ Lifecycle).
        let mut owners = vec![OwnerId::Scene];
        owners.extend(world.live());
        for o in owners {
            abort_trails(model, world, o)?;
        }
        let old = world.scene_index;
        start_scene(model, world, scene)?;
        crate::sound::scene_start(model, world, Some(old), seamless)?;
        crate::parts::scene_start(model, world, seamless);
        // The implicit cut: this tick's frame and the new scene's first
        // tick are applied with the display off, unbudgeted (04 §7 ▸
        // Scene start). Under `seamless` this tick keeps the budget, and
        // the new scene's first tick opens with its map draw, a group
        // exempt from tearing (04 §7 ▸ Tile data under `seamless`).
        if seamless {
            let at = model.scenes[scene].name;
            world.seamless_draw = Some(crate::view::seamless_draw(model, world, at)?);
            crate::change::started(model, world, old, scene);
        } else {
            world.flush_through = Some(world.ticks + 1);
            crate::change::cut(world);
            crate::screen::cut_draw(model, world);
        }
    }
    Ok(())
}
