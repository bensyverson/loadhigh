//! The tick's phases 2 to 4 (04 ▸ 3): timers, the logic walk with its
//! handler entries, resumptions and freezes, synchronous `emit`, and phase
//! 4's `on hit` entries.

use ldh_syntax::ast::Expr;

use crate::depth::EMIT_WEIGHT;
use crate::error::{Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Outcome};
use crate::memory::{OwnerId, TrailSlot, World};
use crate::model::{Model, Trigger};
use crate::race::freeze_waits;
use crate::trail::{Trail, TrailLabel, Wait};
use crate::value::{Storage, Val, store_as};

/// How deep `emit`s may nest at run time. The checker bounds the depth at
/// compile time (04 ▸ 3, ruling 2); this only keeps a gap there from
/// overflowing the host's stack.
const EMIT_DEPTH: u32 = 64;

/// A frozen trail's `wait N` does not count down, except in the tick it was
/// entered, which that turn would not count anyway (04 ▸ 5).
fn freeze(t: &mut Trail<'_>, ticks: u32) {
    freeze_waits(&mut t.frames, &mut t.wait, ticks);
}

impl<'w, 'a> Exec<'w, 'a> {
    /// An `Exec` for another owner's trail, sharing this one's state.
    fn other<'s>(&'s mut self, owner: OwnerId, label: TrailLabel, file: usize) -> Exec<'s, 'a> {
        Exec {
            model: self.model,
            world: &mut *self.world,
            owner,
            label: Some(label),
            file,
            running: crate::exec::Running::Trail,
        }
    }

    /// Runs trail `label` of `owner` until it waits or ends; with `check`,
    /// only if its wait is satisfied. Whether it ran.
    fn resume(&mut self, owner: OwnerId, label: TrailLabel, check: bool) -> R<bool> {
        let Some(o) = self.world.owner_mut(owner) else {
            return Ok(false);
        };
        let TrailSlot::Active(mut t) = std::mem::replace(o.trail(label), TrailSlot::Running) else {
            return Ok(false);
        };
        let mut exec = self.other(owner, label, t.file);
        let due = !check || exec.due(&mut t)?;
        let after = if due {
            t.wait = None;
            match exec.run(&mut t.frames, &mut t.env, 0) {
                Ok(Outcome::Waiting(w)) => {
                    t.wait = Some(w);
                    TrailSlot::Active(t)
                }
                Ok(_) => TrailSlot::Idle,
                Err(e) => {
                    if let Some(o) = self.world.owner_mut(owner) {
                        *o.trail(label) = TrailSlot::Idle;
                    }
                    return Err(e);
                }
            }
        } else {
            TrailSlot::Active(t)
        };
        if let Some(o) = self.world.owner_mut(owner) {
            *o.trail(label) = after;
        }
        Ok(due)
    }

    /// Whether a waiting trail's wait is satisfied now (04 ▸ 3); a trail
    /// that has not run yet is due.
    fn due(&mut self, t: &mut Trail<'a>) -> R<bool> {
        let w = &self.world;
        Ok(match t.wait {
            None | Some(Wait::Branches) => true,
            Some(Wait::Tick { until, .. }) => w.ticks >= until,
            // An edge belongs to its tick: a wait entered this tick sees
            // only a later tick's press (rulings ▸ Nineteenth round 4).
            Some(Wait::Press { button, since }) => w.pressed(button) && w.ticks > since,
            Some(Wait::Release { button, since }) => w.released(button) && w.ticks > since,
            Some(Wait::Until(c)) => self.eval(c, &mut t.env, 0)?.truth(c.syntax().text())?,
            Some(Wait::Issue) => w.suspension.is_none(),
        })
    }

    /// Enters handler `i` of `owner` with `locals` bound and runs it until
    /// it waits or ends.
    pub fn enter(&mut self, owner: OwnerId, i: usize, locals: Vec<(&'a str, Val<'a>)>) -> R<()> {
        let def = self.owner_def(owner);
        let body = def.handlers[i].body.stmts().collect();
        let trail = Trail::new(def.file, body, locals);
        if let Some(o) = self.world.owner_mut(owner) {
            o.handlers[i] = TrailSlot::Active(trail);
        }
        self.resume(owner, TrailLabel::Handler(i), false)?;
        Ok(())
    }

    /// Whether a handler of `owner` may be entered now: idle, its owner
    /// not killed this tick and not frozen (04 ▸ 3, 04 ▸ 5).
    fn enterable(&self, owner: OwnerId, i: usize) -> bool {
        let w = &self.world;
        w.owner(owner).is_some_and(|o| o.handlers[i].is_idle())
            && !w.killed(owner)
            && !w.frozen(owner, TrailLabel::Handler(i))
    }

    /// `emit name(vals)`: the matching handlers' entries run now, owners in
    /// walk order then declaration order, each tested as it is reached
    /// (04 ▸ 3).
    pub fn emit(&mut self, name: &str, vals: Vec<Val<'a>>) -> R<()> {
        if self.world.emit_depth >= EMIT_DEPTH {
            return Err(Unsupported::new("`emit`s nested past the run-time bound", name).into());
        }
        let vals = self.payload(name, vals)?;
        // A nested `emit` stacks a handler's whole run (depth.rs).
        self.deeper(EMIT_WEIGHT, name)?;
        self.world.emit_depth += 1;
        let out = self.emit_walk(name, &vals);
        self.world.emit_depth -= 1;
        self.shallower(EMIT_WEIGHT);
        out
    }

    /// The values `emit name(vals)` passes, each stored as the type the
    /// checker gives the event's binders (event_types.rs; 04 ▸ 6: a literal
    /// takes its place's type), so a handler reads one value whatever its
    /// `emit` wrote (review rv29 F3). A value of a type the checker did not
    /// settle is passed as it is.
    #[inline(never)]
    fn payload(&self, name: &str, vals: Vec<Val<'a>>) -> R<Vec<Val<'a>>> {
        let Some(types) = self.model.program.event_types.get(name) else {
            return Ok(vals);
        };
        vals.into_iter()
            .enumerate()
            .map(|(i, v)| match types.get(i).map(|t| Storage::of(t, name)) {
                Some(Ok(s)) => store_as(v, &s, name),
                _ => Ok(v),
            })
            .collect()
    }

    fn emit_walk(&mut self, name: &str, vals: &[Val<'a>]) -> R<()> {
        let mut owners = vec![OwnerId::Scene];
        owners.extend(self.world.live());
        for o in owners {
            for i in 0..self.owner_def(o).handlers.len() {
                self.event_entry(o, i, name, vals)?;
            }
        }
        Ok(())
    }

    /// Enters handler `i` of `o` if it is `on name`, enterable, and its
    /// guard holds.
    fn event_entry(&mut self, o: OwnerId, i: usize, name: &str, vals: &[Val<'a>]) -> R<()> {
        let def = self.owner_def(o);
        let h = &def.handlers[i];
        let Trigger::Event {
            name: event,
            binders,
        } = &h.trigger
        else {
            return Ok(());
        };
        if *event != name || !self.enterable(o, i) {
            return Ok(());
        }
        let locals: Vec<_> = binders.iter().copied().zip(vals.iter().cloned()).collect();
        // The guard is a level test at the entry, binders bound (04 ▸ 3).
        if !self.guard_holds(o, i, h.guard, &locals, def.file)? {
            return Ok(());
        }
        self.enter(o, i, locals)
    }

    /// One owner's turn in phase 3 (04 ▸ 3): its handlers in declaration
    /// order, then its main script.
    fn turn(&mut self, o: OwnerId) -> R<()> {
        let def = self.owner_def(o);
        for (i, h) in def.handlers.iter().enumerate() {
            // A slot killed this tick runs nothing more (04 ▸ 3).
            if self.world.killed(o) {
                return Ok(());
            }
            let label = TrailLabel::Handler(i);
            let ticks = self.world.ticks;
            if self.world.frozen(o, label) {
                if let Some(TrailSlot::Active(t)) =
                    self.world.owner_mut(o).map(|s| &mut s.handlers[i])
                {
                    freeze(t, ticks);
                }
                continue;
            }
            // An `every` firing is kept across frozen turns and taken at the
            // handler's first unfrozen one, which runs it if the handler is
            // idle and drops it if not (rulings ▸ Fiftieth round 3).
            let every_due = self
                .world
                .owner_mut(o)
                .is_some_and(|s| std::mem::take(&mut s.every_due[i]));
            if !self.world.owner(o).is_some_and(|s| s.handlers[i].is_idle()) {
                self.resume(o, label, true)?;
                // A waiting `when` handler still tracks its condition, so a
                // rise while it waits is ignored, not queued (04 ▸ 2; open
                // question 241).
                if let Trigger::When(c) = h.trigger {
                    self.edge(o, i, c, def.file)?;
                }
                continue;
            }
            let fired = match &h.trigger {
                Trigger::EveryFrame => true,
                Trigger::Every(_) => every_due,
                Trigger::Press(b) => self.world.pressed(*b),
                Trigger::Release(b) => self.world.released(*b),
                Trigger::When(c) => self.edge(o, i, *c, def.file)?,
                Trigger::Event { .. } | Trigger::Hit { .. } => false,
            };
            // A `when` guard on another trigger is a level test (04 ▸ 3).
            let fired = fired
                && (matches!(h.trigger, Trigger::When(_))
                    || self.guard_holds(o, i, h.guard, &[], def.file)?);
            if fired {
                self.enter(o, i, Vec::new())?;
            }
        }
        if self.world.killed(o) {
            return Ok(());
        }
        let ticks = self.world.ticks;
        if self.world.frozen(o, TrailLabel::Main) {
            if let Some(TrailSlot::Active(t)) = self.world.owner_mut(o).map(|s| &mut s.main) {
                freeze(t, ticks);
            }
            return Ok(());
        }
        self.resume(o, TrailLabel::Main, true)?;
        Ok(())
    }

    /// Tests `when c` handler `i`'s condition and keeps it: whether it rose
    /// from false to true (04 ▸ 3).
    fn edge(&mut self, o: OwnerId, i: usize, c: Expr<'a>, file: usize) -> R<bool> {
        let mut exec = self.other(o, TrailLabel::Handler(i), file);
        let now = exec
            .eval(c, &mut Default::default(), 0)?
            .truth(c.syntax().text())?;
        let Some(state) = self.world.owner_mut(o) else {
            return Ok(false);
        };
        let before = std::mem::replace(&mut state.edges[i], now);
        Ok(now && !before)
    }

    /// Phase 4's `on hit` entries for the pairs that overlap, in walk
    /// order, each side's handlers entered at once (04 ▸ 3, collision
    /// pairs).
    fn collisions(&mut self) -> R<()> {
        let live = self.world.live();
        for (i, &a) in live.iter().enumerate() {
            for &b in &live[i + 1..] {
                if !self.overlap(a, b) {
                    continue;
                }
                for (x, y) in [(a, b), (b, a)] {
                    // A pair with a slot killed this tick fires neither side
                    // (rulings ▸ Nineteenth round 3).
                    if self.world.killed(a) || self.world.killed(b) {
                        break;
                    }
                    self.hit(x, y)?;
                }
            }
        }
        Ok(())
    }

    fn hit(&mut self, x: OwnerId, y: OwnerId) -> R<()> {
        let def = self.owner_def(x);
        let y_kind = self.owner_def(y).name;
        let OwnerId::Actor { group, slot } = y else {
            return Ok(());
        };
        let other = Val::Actor(Some(self.world.reference(group, slot)));
        for (k, h) in def.handlers.iter().enumerate() {
            let Trigger::Hit { kind, binder } = &h.trigger else {
                continue;
            };
            // Each entry tests the freeze, since an earlier `on hit` can
            // suspend (rulings ▸ Twenty-second round 2).
            if *kind != y_kind || !self.enterable(x, k) {
                continue;
            }
            let locals: Vec<_> = binder.iter().map(|b| (*b, other.clone())).collect();
            if !self.guard_holds(x, k, h.guard, &locals, def.file)? {
                continue;
            }
            self.enter(x, k, locals)?;
        }
        Ok(())
    }

    /// Whether handler `i` of `owner`'s `when` guard holds with `locals`
    /// (its binders) bound; true with no guard.
    fn guard_holds(
        &mut self,
        owner: OwnerId,
        i: usize,
        guard: Option<Expr<'a>>,
        locals: &[(&'a str, Val<'a>)],
        file: usize,
    ) -> R<bool> {
        let Some(g) = guard else { return Ok(true) };
        let mut env = crate::trail::Env {
            slots: locals.to_vec(),
        };
        let mut exec = self.other(owner, TrailLabel::Handler(i), file);
        exec.eval(g, &mut env, 0)
            .map_err(Fault::outside_trail)?
            .truth(g.syntax().text())
    }

    /// Whether two actors' boxes overlap: each its sprite size at its
    /// position's floor, strictly (the S2 prototype's rule; hitboxes and
    /// the rest of collision geometry are part 2's).
    fn overlap(&self, a: OwnerId, b: OwnerId) -> bool {
        let rect = |o: OwnerId| {
            let def = self.owner_def(o);
            let pos = def.field("pos").expect("every kind has pos");
            match self.world.owner(o).map(|s| &s.fields[pos]) {
                Some(Val::Vec2(x, y)) => (x.raw() >> 8, y.raw() >> 8, def.size.0, def.size.1),
                _ => (0, 0, 0, 0),
            }
        };
        let (ax, ay, aw, ah) = rect(a);
        let (bx, by, bw, bh) = rect(b);
        ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
    }
}

/// Phases 2 to 4 of one tick.
pub fn logic<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let mut exec = Exec {
        model,
        world,
        owner: OwnerId::Scene,
        label: None,
        file: 0,
        running: crate::exec::Running::Trail,
    };
    let mut owners = vec![OwnerId::Scene];
    owners.extend(exec.world.live());
    // Phase 2: `every N` counts down, except where frozen (04 ▸ 3, 04 ▸ 5).
    for &o in &owners {
        let def = exec.owner_def(o);
        for (i, h) in def.handlers.iter().enumerate() {
            let frozen = exec.world.frozen(o, TrailLabel::Handler(i));
            let Some(s) = exec.world.owner_mut(o) else {
                continue;
            };
            if let (Trigger::Every(n), false) = (&h.trigger, frozen) {
                let period = match u32::try_from(*n) {
                    Ok(0) => return Err(Fault::limit(Limit::EveryZero, h.body.0.text())),
                    Ok(p) => p,
                    Err(_) => return Err(Fault::limit(Limit::CountTooLarge, h.body.0.text())),
                };
                s.every[i] -= 1;
                if s.every[i] == 0 {
                    s.every_due[i] = true;
                    s.every[i] = period;
                }
            }
        }
    }
    // Phase 3: the scene, then its actors in slot order (04 ▸ 3).
    for o in owners {
        exec.turn(o)?;
    }
    // Phase 4: `on hit` is frozen with the rest (04 ▸ 5).
    if exec.world.suspension.is_none() {
        exec.collisions()?;
    }
    Ok(())
}
