//! The trace record after a tick (06 ▸ Trace format; `spikes/s2/trace.md`
//! ▸ Record), built in ldh-ir's types, and pokes between ticks.

use std::collections::BTreeMap;

use ldh_ir::ast;
use ldh_ir::{Poke, RawValue, TraceRecord};
use ldh_tables::Value;

use crate::error::RunError;
use crate::memory::{OwnerId, World};
use crate::model::{FieldDef, Model, OwnerDef};
use crate::snapshot::Snapshot;
use crate::value::{Storage, Val};

/// A stored value's traced leaves under `name`: a number as its raw value,
/// a `v2` as `name.x` and `name.y`, a record's fields as `name.field`
/// (the frozen traces' `body.hurt`), a union as `name`, its variant's
/// index, and the current variant's payload fields as `name.field`
/// (question 527 (b)), whatever the place holds. An actor reference, an
/// array or a text has no raw form in ldh-ir's `RawValue` and is left out
/// (06 ▸ Trace format spells a reference `{"slot", "gen"}`, which
/// `RawValue` cannot hold, and spells no text).
fn flatten(
    typed: &ast::Program,
    name: &str,
    v: &Val,
    s: &Storage,
    out: &mut BTreeMap<String, RawValue>,
) {
    // A worklist, so a value nested deep costs heap, not stack.
    let mut todo = vec![(name.to_owned(), v, s)];
    while let Some((name, v, s)) = todo.pop() {
        match (v, s) {
            (Val::Num(n), _) => {
                out.insert(name, n.raw());
            }
            (Val::Vec2(x, y), _) => {
                out.insert(format!("{name}.x"), x.raw());
                out.insert(format!("{name}.y"), y.raw());
            }
            (Val::Record(vals), Storage::Record(id, storages)) => {
                let decl = &typed.records[id.index()];
                for ((f, v), s) in decl.fields.iter().zip(vals).zip(storages) {
                    todo.push((format!("{name}.{}", f.name), v, s));
                }
            }
            (Val::Variant(tag, payload), Storage::Union(id, variants)) => {
                out.insert(name.clone(), RawValue::from(*tag));
                let Some((decl, storages)) = typed.unions[id.index()]
                    .variants
                    .get(*tag as usize)
                    .zip(variants.get(*tag as usize))
                else {
                    continue;
                };
                for ((f, v), s) in decl.fields.iter().zip(payload).zip(storages) {
                    todo.push((format!("{name}.{}", f.name), v, s));
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn fields(
    typed: &ast::Program,
    defs: &[FieldDef<'_>],
    vals: &[Val],
) -> BTreeMap<String, RawValue> {
    let mut out = BTreeMap::new();
    for (d, v) in defs.iter().zip(vals) {
        flatten(typed, d.name, v, &d.storage, &mut out);
    }
    out
}

/// An actor's fields, its `anim` in S7's encoding (assets.rs ▸
/// traced_anim): the animation's first frame + 1, 0 for none.
pub(crate) fn actor_fields(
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

/// The record of the state now.
pub fn record(model: &Model<'_>, world: &World<'_>) -> TraceRecord {
    Snapshot::of(model, world).record(model, &world.shape)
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
        // The ROM's write lands unclamped, as a poke of any field does.
        "camera" => {
            let Val::Vec2(x, y) = &mut world.camera else {
                return Err(bad());
            };
            let c = match rest {
                "x" => x,
                "y" => y,
                _ => return Err(bad()),
            };
            *c = Value::new(p.raw, c.ty());
            return Ok(());
        }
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
                matches!(o, OwnerId::Actor { group, slot: s } if model.groups[*group].kind == k
                    && crate::snapshot::first_index(model, *group) + *s == slot)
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
