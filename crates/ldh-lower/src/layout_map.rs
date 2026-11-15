//! The layout map (06 ▸ The target seam; `spikes/s2/trace.md` ▸ Layout
//! file): each traced path at an absolute address with its type, the tick
//! counter, the scene byte, each slot's kind byte, each pool's slots, each
//! owner's trail records, and the paths a scene's arm alone holds, scoped
//! to that scene. The oracle reads state through it, so nothing above the
//! backend parses an assembler's symbols; `$ready` names the one word the
//! hardware layer sets, by symbol, as gbcli expressions take it.

use ldh_ir::lir::{self, Shape};
use ldh_ir::{Address, FieldSpec, FieldType, Layout, LayoutItem, OrderedMap, TrailAddresses};
use ldh_tables::Scalar;

fn abs(a: u16) -> Address {
    Address::absolute(a)
}

fn field(path: String, address: u16, ty: FieldType) -> LayoutItem {
    LayoutItem::Field {
        path,
        spec: FieldSpec {
            address: abs(address),
            ty,
        },
    }
}

fn word(p: &lir::Program, name: &str) -> u16 {
    p.memory.symbol(name).map_or(0, |s| s.address)
}

/// A record's resume address: the record itself, or past a T's timer.
fn resume(t: &lir::Trail) -> Option<u16> {
    t.record
        .map(|r| if t.shape == Shape::T { r + 2 } else { r })
}

/// The trace path of each slot of a group: `actors.Kind[i]`.
fn slot_paths(p: &lir::Program, g: &lir::SlotGroup) -> Vec<String> {
    let name = &p.kinds[g.kind].name;
    (0..g.slots.len())
        .map(|i| format!("actors.{name}[{}]", g.first_index + i))
        .collect()
}

pub fn layout_map(p: &lir::Program) -> Layout {
    let mut items = vec![
        LayoutItem::Ready("[wReady] == 1".to_owned()),
        field(
            "ticks".into(),
            word(p, "wTicks"),
            FieldType::Scalar(Scalar::U32),
        ),
    ];
    let scenes: Vec<String> = p.scenes.iter().map(|s| s.name.clone()).collect();
    items.push(field(
        "scene".into(),
        word(p, "wScene"),
        FieldType::Enum(scenes),
    ));
    for v in &p.vars {
        items.push(field(
            format!("vars.{}", v.name),
            v.offset,
            FieldType::Scalar(v.ty),
        ));
    }
    let mut scoped = OrderedMap::default();
    let mut excluded = OrderedMap::default();
    let multi = p.scenes.len() > 1;
    for s in &p.scenes {
        for f in &s.fields {
            let path = format!("scene_fields.{}", f.name);
            let elsewhere = p
                .scenes
                .iter()
                .any(|o| o.name != s.name && o.fields.iter().any(|g| g.name == f.name));
            if elsewhere {
                excluded.push(path, "a field of two scenes at two addresses".to_owned());
                continue;
            }
            items.push(field(
                path.clone(),
                s.record + f.offset,
                FieldType::Scalar(f.ty),
            ));
            if multi {
                scoped.push(path, s.name.clone());
            }
        }
    }
    let mut live = OrderedMap::default();
    let mut pools = OrderedMap::default();
    let mut at = OrderedMap::default();
    for s in &p.scenes {
        if let Some(main) = s.trails.iter().find(|t| t.trigger == lir::Trigger::Main)
            && let Some(r) = resume(main)
        {
            let mut m = OrderedMap::default();
            m.push(s.name.clone(), abs(r));
            at.push(s.name.clone(), TrailAddresses::Named(m));
        }
    }
    for g in &p.groups {
        let kind = &p.kinds[g.kind];
        let paths = slot_paths(p, g);
        for (path, &base) in paths.iter().zip(&g.slots) {
            live.push(path.clone(), abs(base));
            items.push(field(
                format!("{path}.gen"),
                base + 1,
                FieldType::Scalar(Scalar::U8),
            ));
            for f in &kind.fields {
                items.push(field(
                    format!("{path}.{}", f.name),
                    base + f.offset,
                    FieldType::Scalar(f.ty),
                ));
            }
            let records: Vec<Address> = kind
                .trails
                .iter()
                .filter_map(resume)
                .map(|r| abs(base + r))
                .collect();
            if !records.is_empty() {
                let key = path.trim_start_matches("actors.").to_owned();
                at.push(key, TrailAddresses::List(records));
            }
            if multi && g.scenes.len() == 1 {
                scoped.push(format!("{path}."), p.scenes[g.scenes[0]].name.clone());
            }
        }
        if let Some(pool) = &g.pool {
            pools.push(pool.clone(), paths);
        }
    }
    if !live.is_empty() {
        items.push(LayoutItem::Live(live));
    }
    if !pools.is_empty() {
        items.push(LayoutItem::Pools(pools));
    }
    if !at.is_empty() {
        items.push(LayoutItem::At(at));
    }
    excluded.push(
        "camera.*, rng.*".to_owned(),
        "the backend keeps no camera and no rand streams yet".to_owned(),
    );
    items.push(LayoutItem::Excluded(excluded));
    if !scoped.is_empty() {
        items.push(LayoutItem::Scoped(scoped));
    }
    Layout { items }
}

/// Whether a layout path is state of scene `scene`'s arm, or of no arm
/// (a `var`, the tick counter): the paths that can be read in that scene.
pub fn path_in_scene(p: &lir::Program, path: &str, scene: usize) -> bool {
    if let Some(name) = path.strip_prefix("scene_fields.") {
        return p.scenes[scene].fields.iter().any(|f| f.name == name);
    }
    if path.starts_with("actors.") {
        return p.groups.iter().any(|g| {
            g.scenes.contains(&scene)
                && slot_paths(p, g).iter().any(|s| {
                    path.strip_prefix(s.as_str())
                        .is_some_and(|r| r.starts_with('.'))
                })
        });
    }
    true
}
