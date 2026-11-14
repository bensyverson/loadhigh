//! The trace record after a tick (06 ▸ Trace format; `spikes/s2/trace.md`
//! ▸ Record), built in ldh-ir's types, and pokes between ticks.

use std::collections::BTreeMap;

use ldh_ir::ast;
use ldh_ir::{ActorRecord, Backlog, Camera, Display, FieldWrite, Poke, RawValue, TraceRecord};
use ldh_tables::Value;

use crate::error::RunError;
use crate::memory::{OwnerId, World};
use crate::model::{FieldDef, Model, OwnerDef};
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

/// An actor's fields, its `anim` in S7's encoding (assets.rs ▸
/// traced_anim): the animation's first frame + 1, 0 for none.
fn actor_fields(
    typed: &ast::Program,
    def: &OwnerDef<'_>,
    vals: &[Val],
) -> BTreeMap<String, RawValue> {
    let mut out = fields(typed, &def.fields, vals);
    if let Some(a) = out.get_mut("anim")
        && def.sprite.is_some()
    {
        *a = crate::assets::traced_anim(typed, def.sprite, *a) as RawValue;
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
                fields: actor_fields(model.typed, def, &a.state.fields),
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
                .map(|(label, stmt)| {
                    let name = crate::wlog::statement_name(model, stmt, world.shape.lines);
                    (label.to_string(), name)
                })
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
    let shape = &world.shape;
    let display = shape.display.then(|| Display {
        backlog: Backlog {
            double: 0,
            visible: world.queue.backlog(),
        },
        pending: 0,
        shown: 0,
        tear: world.queue.tear,
    });
    let wrote = shape.lines.then(|| {
        world
            .wlog
            .iter()
            .map(|(path, st)| FieldWrite {
                path: path.clone(),
                statement: crate::wlog::statement_name(model, st, true),
            })
            .collect()
    });
    TraceRecord {
        actors,
        at,
        budget: None,
        camera: Camera::default(),
        display,
        maps: traced_cells(model, world),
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
        wrote,
    }
}

/// The traced cells of each map the record lists (06: `maps`, present when
/// the layout lists any), each its tile kind's index as the map holds it
/// now; a cell no tile kind fills, or one outside the map, is left out.
fn traced_cells(
    model: &Model<'_>,
    world: &World<'_>,
) -> Option<BTreeMap<String, BTreeMap<String, RawValue>>> {
    if world.shape.cells.is_empty() {
        return None;
    }
    let mut out: BTreeMap<String, BTreeMap<String, RawValue>> = BTreeMap::new();
    for (name, r, c) in &world.shape.cells {
        let Some(i) = model.typed.assets.iter().position(|a| &a.name == name) else {
            continue;
        };
        // A map's shadow is its showing scene's (or one a `settile` or a
        // poke made): a map no scene shows has no cells in RAM to trace, as
        // S2 left it out (`maps: {}` in GameOver).
        let Some(grid) = world.maps.get(i).and_then(Option::as_ref) else {
            continue;
        };
        let cell = grid
            .get(usize::from(*r))
            .and_then(|row| row.get(usize::from(*c)))
            .copied()
            .flatten();
        if let Some(k) = cell {
            out.entry(name.clone())
                .or_default()
                .insert(format!("r{r}c{c}"), RawValue::from(k));
        }
    }
    Some(out)
}

/// Sets one traced field's raw value before a tick (a test's poke):
/// `vars.n`, `scene_fields.n` or `actors.K[i].field` (with `pos.x`). A poke
/// at an actor that is not in the scene does nothing, as the ROM's write
/// lands in a dead slot.
pub fn poke(model: &Model<'_>, world: &mut World<'_>, p: &Poke) -> Result<(), RunError> {
    let bad = || RunError::BadPoke(p.path.clone());
    let (head, rest) = p.path.split_once('.').ok_or_else(bad)?;
    if head == "maps" {
        return poke_cell(model, world, rest, p.raw).ok_or_else(bad);
    }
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

/// `maps.NAME.rRcC`: the cell of a map's shadow, loaded from the map's data
/// first if no scene start or `settile` has; None for a path that names no
/// cell of a map, a map whose cells are in ROM alone (no `ram`, no
/// `edits`: 04 §7 ▸ Logic-readable maps, so no RAM the ROM could poke), or
/// a value that is no tile kind of its tileset.
fn poke_cell(model: &Model<'_>, world: &mut World<'_>, rest: &str, raw: RawValue) -> Option<()> {
    let (name, cell) = rest.split_once('.')?;
    let (r, c) = cell.strip_prefix('r')?.split_once('c')?;
    let (r, c): (usize, usize) = (r.parse().ok()?, c.parse().ok()?);
    let i = model.typed.assets.iter().position(|a| a.name == name)?;
    let ast::AssetData::Map(m) = &model.typed.assets[i].data else {
        return None;
    };
    if m.storage.cells == ast::MapCells::Rom {
        return None;
    }
    let kinds = model.typed.assets.get(m.tileset.index())?.members.len();
    let kind = u16::try_from(raw)
        .ok()
        .filter(|k| usize::from(*k) < kinds)?;
    let shadow = world.maps.get_mut(i)?.get_or_insert_with(|| m.rows.clone());
    *shadow.get_mut(r)?.get_mut(c)? = Some(kind);
    Some(())
}
