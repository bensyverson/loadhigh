//! The trace record after a tick (06 ▸ Trace format; `spikes/s2/trace.md`
//! ▸ Record), built in ldh-ir's types, and pokes between ticks.

use std::collections::BTreeMap;

use ldh_ir::ast;
use ldh_ir::{ActorRecord, Camera, Poke, RawValue, TraceRecord};
use ldh_tables::Value;

use crate::error::RunError;
use crate::memory::{OwnerId, World};
use crate::model::{FieldDef, Model};
use crate::value::{Storage, Val};

/// A stored value's traced leaves under `name`: a number as its raw value,
/// a `v2` as `name.x` and `name.y`, a record's fields as `name.field`
/// (the frozen traces' `body.hurt`). An actor reference or an array has no
/// raw form in ldh-ir's `RawValue` and is left out (06 ▸ Trace format
/// spells a reference `{"slot", "gen"}`, which `RawValue` cannot hold).
fn flatten(
    typed: &ast::Program,
    name: &str,
    v: &Val,
    s: &Storage,
    out: &mut BTreeMap<String, RawValue>,
) {
    match (v, s) {
        (Val::Num(n), _) => {
            out.insert(name.to_owned(), n.raw());
        }
        (Val::Vec2(x, y), _) => {
            out.insert(format!("{name}.x"), x.raw());
            out.insert(format!("{name}.y"), y.raw());
        }
        (Val::Record(vals), Storage::Record(id, storages)) => {
            let decl = &typed.records[id.index()];
            for ((f, v), s) in decl.fields.iter().zip(vals).zip(storages) {
                flatten(typed, &format!("{name}.{}", f.name), v, s, out);
            }
        }
        _ => {}
    }
}

fn fields(typed: &ast::Program, defs: &[FieldDef<'_>], vals: &[Val]) -> BTreeMap<String, RawValue> {
    let mut out = BTreeMap::new();
    for (d, v) in defs.iter().zip(vals) {
        flatten(typed, d.name, v, &d.storage, &mut out);
    }
    out
}

/// The owner's key in `at`: the scene's or kind's name, with `[slot]` for
/// a pooled kind.
fn owner_key(model: &Model<'_>, world: &World<'_>, o: OwnerId) -> String {
    match o {
        OwnerId::Scene => model.scenes[world.scene_index].name.to_owned(),
        OwnerId::Actor { group, slot } => {
            let g = &model.groups[group];
            let name = model.kinds[g.kind].name;
            match g.pool {
                Some(_) => format!("{name}[{slot}]"),
                None => name.to_owned(),
            }
        }
    }
}

/// The record of the state now.
pub fn record(model: &Model<'_>, world: &World<'_>) -> TraceRecord {
    let actors = world
        .spawn_order
        .iter()
        .filter_map(|&(g, s)| {
            let a = world.groups[g].slots[s].as_ref().filter(|a| a.live)?;
            let def = &model.kinds[model.groups[g].kind];
            Some(ActorRecord {
                fields: fields(model.typed, &def.fields, &a.state.fields),
                // The ROM's 8-bit counter.
                generation: world.groups[g].generations[s] as u8,
                kind: def.name.to_owned(),
                slot: s as u8,
            })
        })
        .collect();
    let mut owners = vec![OwnerId::Scene];
    owners.extend(world.live());
    let at = owners
        .into_iter()
        .filter_map(|o| {
            let state = world.owner(o)?;
            let trails = state
                .at
                .iter()
                .map(|(label, stmt)| (label.to_string(), (*stmt).to_owned()))
                .collect();
            Some((owner_key(model, world, o), trails))
        })
        .collect();
    let pools = model
        .groups
        .iter()
        .zip(&world.groups)
        .filter_map(|(def, g)| {
            let live = g.slots.iter().flatten().filter(|a| a.live).count();
            def.pool.map(|p| (p.to_owned(), live as u32))
        })
        .collect();
    let mut rng = BTreeMap::from([("default".to_owned(), world.rng[0].state())]);
    for (def, s) in model.rngs.iter().zip(&world.rng[1..]) {
        rng.insert(def.name.to_owned(), s.state());
    }
    TraceRecord {
        actors,
        at,
        budget: None,
        camera: Camera::default(),
        display: None,
        maps: None,
        measured: None,
        pools,
        rng,
        scene: model.scenes[world.scene_index].name.to_owned(),
        scene_fields: fields(
            model.typed,
            &model.scenes[world.scene_index].fields,
            &world.scene.fields,
        ),
        tick: world.ticks,
        vars: fields(model.typed, &model.vars, &world.vars),
        wrote: None,
    }
}

/// Sets one traced field's raw value before a tick (a test's poke):
/// `vars.n`, `scene_fields.n` or `actors.K[i].field` (with `pos.x`). A poke
/// at an actor that is not in the scene does nothing, as the ROM's write
/// lands in a dead slot.
pub fn poke(model: &Model<'_>, world: &mut World<'_>, p: &Poke) -> Result<(), RunError> {
    let bad = || RunError::BadPoke(p.path.clone());
    let (head, rest) = p.path.split_once('.').ok_or_else(bad)?;
    let (vals, defs, key): (&mut Vec<Val>, &[FieldDef<'_>], &str) = match head {
        "vars" => (&mut world.vars, &model.vars, rest),
        "scene_fields" => (
            &mut world.scene.fields,
            &model.scenes[world.scene_index].fields,
            rest,
        ),
        "actors" => {
            let (who, key) = rest.split_once('.').ok_or_else(bad)?;
            let (kind, slot) = who
                .strip_suffix(']')
                .and_then(|w| w.split_once('['))
                .ok_or_else(bad)?;
            let slot: usize = slot.parse().map_err(|_| bad())?;
            let k = model.kind(kind).ok_or_else(bad)?;
            let found = world.live().into_iter().find(|o| {
                matches!(o, OwnerId::Actor { group, slot: s } if model.groups[*group].kind == k && *s == slot)
            });
            let Some(o) = found else { return Ok(()) };
            let state = world.owner_mut(o).expect("a live actor");
            (&mut state.fields, &model.kinds[k].fields, key)
        }
        _ => return Err(bad()),
    };
    let (name, comp) = match key.split_once('.') {
        Some((n, c)) => (n, Some(c)),
        None => (key, None),
    };
    let i = defs.iter().position(|d| d.name == name).ok_or_else(bad)?;
    match (&mut vals[i], comp) {
        (Val::Num(v), None) => *v = Value::new(p.raw, v.ty()),
        (Val::Vec2(x, _), Some("x")) => *x = Value::new(p.raw, x.ty()),
        (Val::Vec2(_, y), Some("y")) => *y = Value::new(p.raw, y.ty()),
        _ => return Err(bad()),
    }
    Ok(())
}
