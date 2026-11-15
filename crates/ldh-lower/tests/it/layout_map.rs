//! Criterion 6dI: each order program's layout.json lists every traced var
//! and field at an address, read from the program's frozen trace
//! (fixtures/traces/<case>/trace.jsonl), with the trace's own types.

use std::collections::{BTreeMap, BTreeSet};

use ldh_ir::{AddressBase, Layout, LayoutItem};

use crate::support::{ORDER, lower, lower_text, repo};

/// Each traced value path of a frozen trace, with whether it is an actor
/// path (whose presence `$live` decides).
fn traced_paths(case: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(repo().join(format!("fixtures/traces/{case}/trace.jsonl")))
        .unwrap();
    let mut paths = BTreeSet::new();
    for line in text.lines() {
        let r: serde_json::Value = serde_json::from_str(line).unwrap();
        for group in ["vars", "scene_fields"] {
            if let Some(m) = r[group].as_object() {
                paths.extend(m.keys().map(|k| format!("{group}.{k}")));
            }
        }
        for a in r["actors"].as_array().unwrap() {
            let at = format!("actors.{}[{}]", a["kind"].as_str().unwrap(), a["slot"]);
            paths.insert(format!("{at}.gen"));
            let fields = a["fields"].as_object().unwrap();
            paths.extend(fields.keys().map(|k| format!("{at}.{k}")));
        }
    }
    paths
}

/// The frozen cases of program `name`: its own case, and r19-start's
/// second (r19-sw is r19-scenes' second script).
fn cases(name: &str) -> Vec<&'static str> {
    let all: &[(&str, &[&'static str])] = &[
        ("r19-start", &["r19-start", "r19-start2"]),
        ("r19-scenes", &["r19-scenes", "r19-sw"]),
    ];
    match all.iter().find(|(n, _)| *n == name) {
        Some((_, c)) => c.to_vec(),
        None => vec![ORDER.into_iter().find(|n| *n == name).unwrap()],
    }
}

#[test]
fn every_traced_var_and_field_has_an_address_of_its_traced_type() {
    for name in ORDER {
        let p = lower(name);
        let layout = ldh_lower::layout_map(&p);
        // The map survives its own JSON.
        assert_eq!(Layout::from_json(&layout.to_json()).unwrap(), layout);
        let fields: BTreeMap<&str, _> = layout.fields().collect();
        for case in cases(name) {
            let frozen = Layout::from_json(
                &std::fs::read_to_string(
                    repo().join(format!("fixtures/traces/{case}/layout.json")),
                )
                .unwrap(),
            )
            .unwrap();
            let frozen_types: BTreeMap<&str, _> =
                frozen.fields().map(|(p, s)| (p, &s.ty)).collect();
            for path in traced_paths(case) {
                let spec = fields
                    .get(path.as_str())
                    .unwrap_or_else(|| panic!("{name} ({case}): `{path}` has no address"));
                assert!(
                    matches!(spec.address.base, AddressBase::Absolute(a) if a >= 0xC000),
                    "{name}: `{path}` at {:?}",
                    spec.address
                );
                // Where S2's layout typed the path, the type agrees.
                if let Some(ty) = frozen_types.get(path.as_str()) {
                    assert_eq!(&&spec.ty, ty, "{name}: `{path}`");
                }
            }
        }
    }
}

#[test]
fn the_tick_counter_scene_and_live_bytes_are_mapped() {
    for name in ORDER {
        let p = lower(name);
        let layout = ldh_lower::layout_map(&p);
        let fields: BTreeMap<&str, _> = layout.fields().collect();
        assert_eq!(fields["ticks"].ty.to_string(), "u32", "{name}");
        assert_eq!(layout.ready(), Some("[wReady] == 1"));
        let live = layout.items.iter().find_map(|i| match i {
            LayoutItem::Live(m) => Some(m.len()),
            _ => None,
        });
        let slots: usize = p.groups.iter().map(|g| g.slots.len()).sum();
        assert_eq!(live.unwrap_or(0), slots, "{name}");
        if p.scenes.len() > 1 {
            assert!(fields.contains_key("scene"), "{name}");
        }
    }
}

/// Two programs' values at one address only where their scenes cannot
/// coexist: within one scene no two traced bytes overlap.
#[test]
fn no_two_traced_values_of_one_scene_share_a_byte() {
    for name in ORDER {
        let p = lower(name);
        let layout = ldh_lower::layout_map(&p);
        for (si, s) in p.scenes.iter().enumerate() {
            let mut taken: BTreeMap<u16, String> = BTreeMap::new();
            for (path, spec) in layout.fields() {
                if !ldh_lower::path_in_scene(&p, path, si) {
                    continue;
                }
                let AddressBase::Absolute(a) = spec.address.base else {
                    panic!("{path}");
                };
                let width = match spec.ty.to_string().as_str() {
                    "u32" => 4,
                    "px" => 3,
                    "u16" | "i16" | "fx" => 2,
                    _ => 1,
                };
                for b in a..a + width {
                    if let Some(other) = taken.insert(b, path.to_owned()) {
                        panic!("{name} {}: `{path}` and `{other}` share {b:#06x}", s.name);
                    }
                }
            }
        }
    }
}

/// `ldh measure` exempts a tick that started a scene, a restart included
/// (04 §3: `goto` the current scene restarts it), which the scene byte
/// alone cannot show: every layout's one `$measured` names the
/// scene-start counter, a u16 as `$measured` reads, beside a write
/// queue's `tear_unallowed` when there is one (review rv116 F1).
#[test]
fn every_layout_names_the_scene_start_counter() {
    let measured = |text: &str| {
        let p = lower_text("p", text).unwrap();
        let layout = ldh_lower::layout_map(&p);
        let starts = p.memory.symbol("wSceneStarts").expect("wSceneStarts");
        assert_eq!(starts.bytes, 2);
        let all: Vec<_> = layout
            .items
            .iter()
            .filter_map(|i| match i {
                LayoutItem::Measured(m) => Some(m.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(all.len(), 1, "one `$measured`");
        let m = all.into_iter().next().unwrap();
        let at = m
            .iter()
            .find(|(n, _)| *n == ldh_ir::SCENE_STARTS)
            .map(|(_, a)| a.clone())
            .expect("scene_starts");
        assert_eq!(at.base, AddressBase::Absolute(starts.address));
        m.iter().map(|(n, _)| n.to_owned()).collect::<Vec<String>>()
    };
    let head = "game P { target: dmg, edition: 1 }\n";
    let quiet = measured(&format!(
        "{head}scene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(quiet, [ldh_ir::SCENE_STARTS]);
    let queued = measured(&format!(
        "{head}scene S {{\n  text \"A\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(queued.iter().any(|n| n == "tear_unallowed"), "{queued:?}");
}
