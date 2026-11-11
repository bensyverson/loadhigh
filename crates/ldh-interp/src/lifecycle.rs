//! Owners' lives: an owner's start, spawn at the statement, kill, `for`
//! over a pool, and phase 5 (kills, then spawns go live, then `goto`; 04 ▸
//! 3 ▸ Lifecycle).

use std::collections::BTreeMap;

use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{Arg, Expr, ForStmt};

use crate::arith::typed_pair;
use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::{Actor, Group, OwnerId, OwnerState, TrailSlot, World};
use crate::model::{Init, Model, OwnerDef, Trigger, plain_init};
use crate::race::finally_bodies;
use crate::trail::{Env, Frame, Trail};
use crate::value::{ActorRef, Val, store_as, store_like};

impl<'a> Exec<'_, 'a> {
    /// Each field's starting value: its default, else its zero.
    pub fn start_fields(&mut self, def: &OwnerDef<'a>) -> R<Vec<Val<'a>>> {
        let mut out = Vec::with_capacity(def.fields.len());
        for f in &def.fields {
            let v = match (plain_init(f), f.init) {
                (Some(v), _) => v,
                (None, Init::Expr(e)) => {
                    let saved = std::mem::replace(&mut self.file, def.file);
                    let v = self.eval(e, &mut Env::default(), 0);
                    self.file = saved;
                    store_as(v?, &f.storage, e.syntax().text())?
                }
                (None, _) => unreachable!("plain_init covers every other start"),
            };
            out.push(v);
        }
        Ok(out)
    }

    /// `spawn kind(args) [in pool]`: the lowest free slot is reserved now,
    /// its fields set, defaults then arguments; None when the pool is full
    /// (04 ▸ 3, spawn at the statement).
    pub fn spawn(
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
        let mut fields = self.start_fields(def)?;
        for a in &args {
            let label = a
                .label()
                .ok_or_else(|| Unsupported::new("a spawn argument without a label", at))?;
            let i = def
                .field(label.text)
                .ok_or_else(|| Unsupported::new("a spawn argument naming no field", at))?;
            let v = self.eval(self.need(a.value(), at)?, env, base)?;
            fields[i] = store_like(v, &fields[i], at)?;
        }
        let state = start_state(def, fields);
        self.world.groups[g].slots[slot] = Some(Actor {
            state,
            live: false,
            killed: false,
        });
        self.world.spawn_order.push((g, slot));
        Ok(Some(self.world.reference(g, slot)))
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
        let items = match iterable {
            Expr::Name(n) if self.res(iterable.syntax()) == Some(&Resolution::Item(Def::Pool)) => {
                let name = n.name().map(|n| n.text).unwrap_or("");
                let g = self
                    .model
                    .pool(name)
                    .ok_or_else(|| Unsupported::new("a pool", at))?;
                let w = &self.world;
                (0..w.groups[g].slots.len())
                    .filter(|&s| w.groups[g].slots[s].as_ref().is_some_and(|a| a.live))
                    .map(|s| Val::Actor(Some(w.reference(g, s))))
                    .collect()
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
                match (&lo, &hi) {
                    (Val::IntLit(a), Val::IntLit(z)) => (*a..*z + incl).map(Val::IntLit).collect(),
                    _ => {
                        let (a, z) = typed_pair(&lo, &hi, at)?;
                        (a.raw()..z.raw() + incl)
                            .map(|i| Val::Num(ldh_tables::Value::new(i, a.ty())))
                            .collect()
                    }
                }
            }
            e => match self.eval(e, env, base)? {
                Val::Array(items) => items,
                _ => return Err(Unsupported::new("a `for` over this", at).into()),
            },
        };
        Ok(Flow::Push(Frame::For {
            binder,
            items,
            next: 0,
            body,
            env_len: env.slots.len(),
        }))
    }
}

/// An owner's trails and timers as it starts: handlers idle, the main
/// script not yet run, `when` edges false, `every N` counting down (04 ▸
/// 3).
pub fn start_state<'a>(def: &OwnerDef<'a>, fields: Vec<Val<'a>>) -> OwnerState<'a> {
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
                Trigger::Every(k) => k + 1,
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

/// Starts scene `index`: its fields at their defaults, its pools empty, no
/// suspension (04 ▸ 3 ▸ Lifecycle).
pub fn start_scene<'a>(model: &Model<'a>, world: &mut World<'a>, index: usize) -> R<()> {
    let def = &model.scenes[index];
    // The new scene's, with no fields yet, while its defaults are computed,
    // so a default cannot read the old scene's fields.
    world.scene = start_state(def, Vec::new());
    world.scene_index = index;
    let fields = Exec {
        model,
        world: &mut *world,
        owner: OwnerId::Scene,
        label: None,
        file: def.file,
    }
    .start_fields(def)?;
    world.scene = start_state(def, fields);
    world.scene_index = index;
    world.groups = empty_groups(model);
    world.spawn_order.clear();
    world.suspender = None;
    Ok(())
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
        let mut bodies = Vec::new();
        finally_bodies(&t.frames, &mut bodies);
        if bodies.is_empty() {
            continue;
        }
        let mut exec = Exec {
            model,
            world: &mut *world,
            owner,
            label: None,
            file: t.file,
        };
        exec.run_finally(bodies, &mut t.env, 0)?;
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
                if world
                    .suspender
                    .is_some_and(|(o, _)| o == OwnerId::Actor { group: g, slot: s })
                {
                    world.suspender = None;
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
