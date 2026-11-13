//! Owners' lives: an owner's start, spawn at the statement, kill, `for`
//! over a pool, and phase 5 (kills, then spawns go live, then `goto`; 04 ▸
//! 3 ▸ Lifecycle).

use std::collections::BTreeMap;

use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{Arg, Expr, ForStmt, SpawnExpr};

use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::{Actor, Group, OwnerId, OwnerState, TrailSlot, World};
use crate::model::{Init, Model, OwnerDef, Trigger, plain_init};
use crate::trail::{Env, ForOver, Frame, Trail};
use crate::value::{ActorRef, Val, store_as};

impl<'a> Exec<'_, 'a> {
    /// Sets the fields of `owner`, whose state starts with none, each to
    /// its default, else its zero, in declaration order. A default runs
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
            file: def.file,
            running: crate::exec::Running::Trail,
            scope: Default::default(),
        };
        let mut killed = false;
        for f in &def.fields {
            let v = match (plain_init(f), f.init) {
                _ if killed => f.storage.zero(),
                (Some(v), _) => v,
                (None, Init::Expr(e)) => match exec.eval(e, &mut Env::default(), 0) {
                    Err(Fault::Stopped(_)) if exec.world.killed(owner) => {
                        killed = true;
                        f.storage.zero()
                    }
                    v => store_as(
                        v.map_err(Fault::outside_trail)?,
                        &f.storage,
                        e.syntax().text(),
                    )?,
                },
                (None, _) => unreachable!("plain_init covers every other start"),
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

    /// `spawn kind(args) [in pool]`: the lowest free slot is reserved now,
    /// its fields set, defaults then arguments; None when the pool is full
    /// (04 ▸ 3, spawn at the statement). Weighed for the frames a default
    /// or an argument that calls a spawning proc stacks (depth.rs).
    pub fn spawn(
        &mut self,
        kind: &str,
        pool: Option<&str>,
        args: Vec<Arg<'a>>,
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Option<ActorRef>> {
        self.deeper(crate::depth::SPAWN_WEIGHT, at)?;
        let out = self.spawn_in(kind, pool, args, env, base, at);
        self.shallower(crate::depth::SPAWN_WEIGHT);
        out
    }

    fn spawn_in(
        &mut self,
        kind: &str,
        pool: Option<&str>,
        args: Vec<Arg<'a>>,
        env: &mut Env<'a>,
        base: usize,
        at: &str,
    ) -> R<Option<ActorRef>> {
        let k = self
            .model
            .kind(kind)
            .ok_or_else(|| Unsupported::new("a kind", at))?;
        let g = self
            .model
            .group(k, pool)
            .ok_or_else(|| Unsupported::new("a pool of that kind", at))?;
        let Some(slot) = self.world.groups[g].slots.iter().position(Option::is_none) else {
            return Ok(None);
        };
        let def = &self.model.kinds[k];
        // The slot is reserved before the defaults run, so they run in it.
        self.world.groups[g].slots[slot] = Some(Actor {
            state: start_state(def, Vec::new()),
            live: false,
            killed: false,
        });
        let id = OwnerId::Actor { group: g, slot };
        self.start_fields(id, def)?;
        for a in &args {
            let label = a
                .label()
                .ok_or_else(|| Unsupported::new("a spawn argument without a label", at))?;
            let i = def
                .field(label.text)
                .ok_or_else(|| Unsupported::new("a spawn argument naming no field", at))?;
            // A stop here would leave the slot half made, reserved but in
            // no walk order: kept the Unsupported it was.
            let v = self
                .eval(self.need(a.value(), at)?, env, base)
                .map_err(Fault::outside_trail)?;
            let place = crate::place::PlaceRef {
                root: crate::place::Root::Field(id, i),
                path: Vec::new(),
            };
            self.write(&place, v, env, at)?;
        }
        self.world.spawn_order.push((g, slot));
        Ok(Some(self.world.reference(g, slot)))
    }

    /// `spawn kind(args) [in pool]` as a right side: the reference, or
    /// `none` when the pool is full.
    pub(crate) fn spawn_expr(
        &mut self,
        s: SpawnExpr<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val> {
        let at = s.0.text();
        let kind = s.kind_name().map(|n| n.text).unwrap_or("");
        let pool = s.pool().map(|n| n.text);
        let r = self.spawn(kind, pool, s.args().collect(), env, base, at)?;
        Ok(Val::Actor(r))
    }

    /// Marks an actor killed this tick; phase 5 frees it (04 ▸ 3).
    pub fn kill(&mut self, id: OwnerId) {
        if let OwnerId::Actor { group, slot } = id
            && let Some(a) = self.world.groups[group].slots[slot].as_mut()
        {
            a.killed = true;
        }
    }

    /// `for x in pool`, `for i in a..b` or `for x in array`: the values
    /// taken at loop entry (04 ▸ 3, kill during iteration).
    pub(crate) fn for_loop(
        &mut self,
        f: ForStmt<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = f.0.text();
        let binder = f
            .pattern()
            .and_then(|p| crate::arith::binder(&p))
            .ok_or_else(|| Unsupported::new("a `for` pattern other than a name", at))?;
        let iterable = self.need(f.iterable(), at)?;
        let body = self.need(f.body(), at)?;
        let (items, over) = match iterable {
            Expr::Name(n) if self.res(iterable.syntax()) == Some(&Resolution::Item(Def::Pool)) => {
                let name = n.name().map(|n| n.text).unwrap_or("");
                let g = self
                    .model
                    .pool(name)
                    .ok_or_else(|| Unsupported::new("a pool", at))?;
                let w = &self.world;
                let items = (0..w.groups[g].slots.len())
                    .filter(|&s| w.groups[g].slots[s].as_ref().is_some_and(|a| a.live))
                    .map(|s| Val::Actor(Some(w.reference(g, s))))
                    .collect::<Vec<_>>();
                (items, ForOver::Pool)
            }
            Expr::Binary(b)
                if matches!(
                    b.op(),
                    Some(ldh_syntax::ast::BinOp::Range | ldh_syntax::ast::BinOp::RangeIncl)
                ) =>
            {
                let lo = self.eval(self.need(b.lhs(), at)?, env, base)?;
                let hi = self.eval(self.need(b.rhs(), at)?, env, base)?;
                let incl = i64::from(b.op() == Some(ldh_syntax::ast::BinOp::RangeIncl));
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
                    .checked_add(incl)
                    .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at))?;
                return Ok(Flow::Push(Frame::Range {
                    binder,
                    next,
                    end,
                    ty,
                    body,
                    env_len: env.slots.len(),
                }));
            }
            e => match self.eval(e, env, base)? {
                Val::Array(items) => (items, ForOver::Array),
                _ => return Err(Unsupported::new("a `for` over this", at).into()),
            },
        };
        Ok(Flow::Push(Frame::For {
            binder,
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
            TrailSlot::Active(Trail::new(def.file, def.script.clone(), Vec::new()))
        },
        edges: vec![false; n],
        // `every N` first fires N ticks after the owner's first tick; phase
        // 2 counts down from that first tick, so it starts one higher.
        every: def
            .handlers
            .iter()
            .map(|h| match h.trigger {
                Trigger::Every(k) => u32::try_from(k).map_or(0, |k| k.saturating_add(1)),
                _ => 0,
            })
            .collect(),
        every_due: vec![false; n],
        at: BTreeMap::new(),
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
        })
        .collect()
}

/// Starts scene `index`: its pools empty, no suspension, then its fields
/// at their defaults (04 ▸ 3 ▸ Lifecycle). The pools are emptied first, so
/// a default sees none of the old scene's actors, and an actor a default
/// spawns is the new scene's (review rv25 F6).
pub fn start_scene<'a>(model: &Model<'a>, world: &mut World<'a>, index: usize) -> R<()> {
    let def = &model.scenes[index];
    world.groups = empty_groups(model);
    world.spawn_order.clear();
    world.suspension = None;
    // The new scene's, with no fields yet, while its defaults are computed,
    // so a default cannot read the old scene's fields.
    world.scene = start_state(def, Vec::new());
    world.scene_index = index;
    Exec {
        model,
        world: &mut *world,
        owner: OwnerId::Scene,
        label: None,
        file: def.file,
        running: crate::exec::Running::Trail,
        scope: Default::default(),
    }
    .start_fields(OwnerId::Scene, def)
}

/// Aborts `owner`'s trails: each one's `finally` bodies run, innermost
/// first, handlers in declaration order then the main script (04 ▸ 3 ▸
/// Lifecycle; the order between trails is open question 243).
fn abort_trails<'a>(model: &Model<'a>, world: &mut World<'a>, owner: OwnerId) -> R<()> {
    let Some(state) = world.owner_mut(owner) else {
        return Ok(());
    };
    let mut trails: Vec<Trail<'a>> = Vec::new();
    for slot in state
        .handlers
        .iter_mut()
        .chain(std::iter::once(&mut state.main))
    {
        if let TrailSlot::Active(t) = std::mem::replace(slot, TrailSlot::Idle) {
            trails.push(t);
        }
    }
    for mut t in trails {
        let mut exec = Exec {
            model,
            world: &mut *world,
            owner,
            label: None,
            file: t.file,
            running: crate::exec::Running::Trail,
            scope: Default::default(),
        };
        // The slot's death or the scene change ends any suspension here.
        exec.abort(&mut t.frames, &mut t.env, 0)?;
    }
    Ok(())
}

/// Phase 5: kills apply first (slots freed, generations bumped, a dead
/// issuer's suspension ended), then this tick's spawns go live, then a
/// `goto` starts its scene (04 ▸ 3, 04 ▸ 5).
pub fn phase5<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    for g in 0..world.groups.len() {
        for s in 0..world.groups[g].slots.len() {
            if world.groups[g].slots[s].as_ref().is_some_and(|a| a.killed) {
                // A killed actor's trails are aborted as it is freed (open
                // question 243).
                abort_trails(model, world, OwnerId::Actor { group: g, slot: s })?;
                world.groups[g].slots[s] = None;
                world.groups[g].generations[s] = world.groups[g].generations[s].wrapping_add(1);
                world.spawn_order.retain(|&x| x != (g, s));
                // A slot's death ends its suspension (04 ▸ 5; rulings ▸
                // Fourteenth round 4).
                if world
                    .suspension
                    .is_some_and(|x| x.issuer.0 == OwnerId::Actor { group: g, slot: s })
                {
                    world.suspension = None;
                }
            }
        }
    }
    for g in &mut world.groups {
        for a in g.slots.iter_mut().flatten() {
            a.live = true;
        }
    }
    if let Some(scene) = world.goto.take() {
        // The old scene's live trails are aborted now, their `finally`
        // bodies run in this tick (04 ▸ 3 ▸ Lifecycle).
        let mut owners = vec![OwnerId::Scene];
        owners.extend(world.live());
        for o in owners {
            abort_trails(model, world, o)?;
        }
        start_scene(model, world, scene)?;
    }
    Ok(())
}
