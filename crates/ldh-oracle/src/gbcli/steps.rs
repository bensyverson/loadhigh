//! A ROM run a tick at a time, for a driver that chooses each tick's
//! input as it goes (07 ▸ `ldh test --on rom`, whose `hold … until` and
//! `expect within` decide after each tick): the same boundary requests
//! [`super::run_rom`] makes, one per call. A record's `display`,
//! `measured` and `sound` are this boundary's reads, not the next one's
//! as `run_rom` shifts them, since the next tick's input is not known yet.

use std::collections::BTreeSet;

use gbcli_protocol::Op;
use ldh_ir::{Button, Poke, TraceRecord};

use super::{HarnessError, Plan, Serve, boundary_record, keys};
use crate::compare::{FieldValue, flatten, owner_of};

/// A ROM run's position: the next tick and the buttons held into it.
#[derive(Debug)]
pub struct Steps {
    tick: u32,
    held: BTreeSet<Button>,
}

impl Steps {
    /// Runs the ROM `serve` holds to the layout's `$ready`, before tick 0.
    pub fn start(serve: &mut Serve, plan: &Plan) -> Result<Steps, HarnessError> {
        serve.call(Op::Run(plan.ready()))?;
        Ok(Steps {
            tick: 0,
            held: BTreeSet::new(),
        })
    }

    /// The next tick with `held` and `pokes` applied before it: the state
    /// after it.
    pub fn tick(
        &mut self,
        serve: &mut Serve,
        plan: &Plan,
        held: &[Button],
        pokes: &[Poke],
    ) -> Result<TraceRecord, HarnessError> {
        let now: BTreeSet<Button> = held.iter().copied().collect();
        let events = keys::changes(&self.held, &now);
        let record = boundary_record(serve, plan, self.tick, events, pokes)?;
        self.held = now;
        self.tick += 1;
        Ok(record)
    }
}

/// The pokes that carry the compared changes from `prev` to `now`, two
/// records of one machine between ticks, to another machine at `prev`;
/// or why they cannot: a changed path `plan` does not read (so cannot
/// write), an actor that began or ended, or a scene that changed.
pub fn pokes_between(
    plan: &Plan,
    prev: &TraceRecord,
    now: &TraceRecord,
) -> Result<Vec<Poke>, String> {
    let (a, b) = (flatten(prev), flatten(now));
    let mut pokes = Vec::new();
    for (path, v) in &b {
        if path == "ticks" || a.get(path) == Some(v) {
            continue;
        }
        let Some(old) = a.get(path) else {
            let who = owner_of(path).unwrap_or(path);
            return Err(format!("it spawns {who}, which no poke can"));
        };
        let (FieldValue::Int(raw), FieldValue::Int(_)) = (v, old) else {
            return Err(format!("it changes {path} to {v}, which no poke can"));
        };
        if !plan.fields.iter().any(|f| &f.path == path) {
            return Err(format!("it writes {path}, which the layout does not place"));
        }
        pokes.push(Poke {
            path: path.clone(),
            raw: *raw,
        });
    }
    if let Some(path) = a.keys().find(|p| !b.contains_key(*p)) {
        let who = owner_of(path).unwrap_or(path);
        return Err(format!("it ends {who}, which no poke can"));
    }
    Ok(pokes)
}
