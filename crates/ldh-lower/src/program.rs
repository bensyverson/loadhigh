//! The lowering's order: the walk-ordered model, the static words and
//! fields, each trail's code, the analysis, the records and the union,
//! then the walks and dispatches (lib.rs ▸ [`crate::lower`]).

use ldh_ir::lir::{
    self, EndAction, Idle, Kind, Scene, ScriptOwner, Shape, SlotGroup, SuspendSite, Symbol, Term,
    Trail, Trigger,
};
use ldh_ir::{Button, ast};

use crate::LowerError;
use crate::analysis::{self, OwnerKey, TrailRef, analyze};
use crate::code::{Lower, ScriptCode, Turn};
use crate::memory::{self, records};
use crate::model::{Model, TrailSrc};
use crate::statics::{ACTOR_BASE, Statics};
use crate::walk::Walks;

/// The idle value and end action a trail's trigger gives, its entry being
/// block 0 (patterns.md §8 ▸ Idle trail values; T10, T11).
fn idle_and_end(t: &TrailSrc<'_>) -> (Idle, EndAction) {
    if t.is_d() {
        return (Idle::None, EndAction::Ret);
    }
    match t.trigger {
        Trigger::Main => (Idle::Block(0), EndAction::Null),
        Trigger::Event(_) | Trigger::Hit(_) | Trigger::Branch => (Idle::Null, EndAction::Null),
        Trigger::Every(n) => {
            // Model::trigger refuses an `every` past 65,534. The walk counts
            // the timer at the owner's first turn, and `every N` first fires
            // N ticks after it (04 §3), so the first count is N + 1; each
            // rearm, counted from the firing's own turn, is N (rv114 F1).
            let n = n.min(u32::from(u16::MAX - 1)) as u16;
            (Idle::Timer(n + 1), EndAction::Rearm(n))
        }
        Trigger::Press(_) | Trigger::Release(_) | Trigger::EveryFrame | Trigger::When => {
            (Idle::Block(0), EndAction::Idle(0))
        }
    }
}

fn lower_trail(
    m: &Model<'_>,
    statics: &Statics,
    (owner, trail): (ScriptOwner, usize),
    t: &TrailSrc<'_>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<(ScriptCode, Idle), LowerError> {
    let (idle, end) = idle_and_end(t);
    let o = t.origin;
    let mut l = Lower::new(m, statics, owner, end, site_count, site_pooled, literals);
    l.own_trail = trail;
    l.cur_trail = trail;
    l.binders = t.binders.iter().map(|b| b.0).collect();
    if let Trigger::Hit(k) = t.trigger {
        l.hit_kind = Some(k);
    }
    if matches!(t.trigger, Trigger::Event(_) | Trigger::Hit(_)) {
        l.turn = Turn::NESTED;
    }
    let entry = l.new_block(o);
    l.enter(entry);
    // A waiting `on press`'s idle resume is its edge block (T9).
    let edge: Option<(ast::ButtonSet, Button)> = match t.trigger {
        Trigger::Press(b) if !t.is_d() => Some((ast::ButtonSet::Pressed, b)),
        Trigger::Release(b) if !t.is_d() => Some((ast::ButtonSet::Released, b)),
        _ => None,
    };
    if let Some((set, button)) = edge {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        let cond = lir::Cond::Button { set, button };
        l.finish(
            o,
            Term::If {
                cond,
                then: body,
                otherwise: ret,
            },
        );
        l.enter(body);
    }
    if let Some(when) = t.when {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        l.branch(when, body, ret)?;
        l.enter(body);
    }
    l.block(t.block)?;
    if l.is_open() {
        l.finish(o, Term::End(end));
    }
    Ok((l.finish_script(entry), idle))
}

pub(crate) fn lower(
    checked: &ldh_check::Checked<'_>,
    art: &[lir::SheetArt],
) -> Result<lir::Program, LowerError> {
    let m = Model::new(checked)?;
    crate::settings::refuse_unbuilt(&m)?;
    let target = m.p.game.as_ref().map_or(ast::Target::Dmg, |g| g.target);
    let profile = target.profile();
    let page = profile.ram_page;
    let shown = crate::scene_maps::shown_all(&m, profile)?;
    let statics = Statics::new(&m, page, profile.wram.start())?;
    let camera = (statics.camera.as_ref())
        .map(|_| crate::camera::camera(&m, profile, &shown))
        .transpose()?;
    let kind_base = analysis::kind_bases(&m)?;

    let mut site_count = 0;
    let mut site_pooled = Vec::new();
    let mut literals = crate::text::Literals::default();
    let mut code = Vec::new();
    let mut idles = Vec::new();
    let mut owners = Vec::new();
    let mut branches = Vec::new();
    for (k, ts) in m.kind_trails.iter().enumerate() {
        for (j, t) in ts.iter().enumerate() {
            let owner = ScriptOwner::Kind(k);
            // A `race` branch's code is its parent trail's script's, the
            // last one lowered (races.rs).
            if t.is_branch() {
                branches.push((OwnerKey::Kind(k), j, kind_base[k] + j as u8, code.len() - 1));
                continue;
            }
            let (c, idle) = lower_trail(
                &m,
                &statics,
                (owner, j),
                t,
                &mut site_count,
                &mut site_pooled,
                &mut literals,
            )?;
            code.push(c);
            idles.push(idle);
            owners.push((OwnerKey::Kind(k), j, kind_base[k] + j as u8, owner));
        }
    }
    for (s, ts) in m.scene_trails.iter().enumerate() {
        for (j, t) in ts.iter().enumerate() {
            let owner = ScriptOwner::Scene(s);
            // A `race` branch's code is its parent trail's script's, the
            // last one lowered (races.rs).
            if t.is_branch() {
                branches.push((OwnerKey::Scene(s), j, j as u8, code.len() - 1));
                continue;
            }
            let (c, idle) = lower_trail(
                &m,
                &statics,
                (owner, j),
                t,
                &mut site_count,
                &mut site_pooled,
                &mut literals,
            )?;
            code.push(c);
            idles.push(idle);
            owners.push((OwnerKey::Scene(s), j, j as u8, owner));
        }
    }
    // The effect player is lowered with the trails, so the std.sound
    // procs it calls are lowered as routines, then taken out (effects.rs).
    let player = crate::effects::player(
        &m,
        &statics,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?;
    let player_tables = match player {
        Some((c, tables)) => {
            code.push(c);
            Some(tables)
        }
        None => None,
    };
    let routine_ids = crate::routines::lower_all(
        &m,
        &statics,
        &mut code,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?;
    let mut player = player_tables.map(|t| (code.remove(owners.len()), t));
    let mut tables = crate::arrays::number_tables(m.p, m.refs, &mut code)?;
    if let Some((c, own)) = player.as_mut() {
        crate::arrays::move_tables(c, tables.len());
        tables.append(own);
    }
    let mut sound = crate::effects::sound(m.p, &statics)?;
    let src = |o: OwnerKey, j: usize| match o {
        OwnerKey::Kind(k) => &m.kind_trails[k][j],
        OwnerKey::Scene(s) => &m.scene_trails[s][j],
    };
    let trails: Vec<TrailRef<'_, '_>> = owners
        .iter()
        .enumerate()
        .map(|(script, &(owner, index, place, _))| (owner, index, place, script))
        .chain(branches.iter().copied())
        .map(|(owner, index, place, script)| TrailRef {
            owner,
            index,
            src: src(owner, index),
            script,
            place,
        })
        .collect();
    let facts = analyze(&m, &statics, &trails, &code)?;
    if facts.compares {
        for t in trails.iter().filter(|t| !t.src.is_branch()) {
            let p4 = matches!(t.src.trigger, Trigger::Hit(_)).then_some(facts.phase4);
            crate::places::store_places(&mut code[t.script], t.place, p4);
        }
    }

    // Records, then the union.
    let fields_end = |fields: &[lir::Field], floor: u16| {
        fields
            .iter()
            .map(|f| f.offset + f.ty.bytes() as u16)
            .max()
            .unwrap_or(floor)
            .max(floor)
    };
    let kind_records: Vec<_> = (0..m.kinds.len())
        .map(|k| {
            let end = fields_end(&statics.kind_lir_fields[k], ACTOR_BASE);
            records(end, &facts.kind_shapes[k], &facts.kind_links[k])
        })
        .collect();
    let scene_records: Vec<_> = (0..m.scenes.len())
        .map(|s| {
            let end = fields_end(&statics.scene_lir_fields[s], 1);
            records(end, &facts.scene_shapes[s], &facts.scene_links[s])
        })
        .collect();
    let kind_names: Vec<String> = m
        .kinds
        .iter()
        .map(|k| m.p.kinds[k.index()].name.clone())
        .collect();
    let scene_sizes: Vec<u16> = scene_records.iter().map(|r| r.end).collect();
    let kind_sizes: Vec<u16> = kind_records.iter().map(|r| r.end).collect();
    let shadow_bytes = crate::scene_maps::shadow_bytes(&m);
    let union = memory::union(
        &statics,
        &scene_sizes,
        &shadow_bytes,
        &kind_sizes,
        &kind_names,
        page,
        profile.wram.end(),
    )?;
    crate::memory::place_singles(&mut code, &union.slots);
    let mut end = union.start + union.len;
    let mut spill_symbols = Vec::new();
    crate::spills::place_spills(&mut code, &mut end, page, &mut spill_symbols);
    if u32::from(end) + u32::from(profile.stack_bytes) > u32::from(profile.wram.end()) + 1 {
        return Err(LowerError::Unsupported {
            what: "a program whose state overruns WRAM".into(),
            at: String::new(),
        });
    }

    let all_sites: Vec<usize> = (0..site_count).collect();
    let make_trail =
        |o: OwnerKey, j: usize, shape: Shape, record: Option<u16>, link: bool, kills: bool| {
            let t = trails
                .iter()
                .find(|t| t.owner == o && t.index == j)
                .expect("trail");
            let own = code[t.script].sites.clone();
            let pooled = matches!(o, OwnerKey::Kind(k) if statics.pooled[k]);
            // A branch is its parent trail's: frozen and owner-tested as it
            // is, null until its fork, and holding no site of its own.
            let branch = t.src.is_branch();
            Trail {
                name: t.src.name.clone(),
                trigger: t.src.trigger.clone(),
                shape,
                record,
                link,
                idle: if branch { Idle::Null } else { idles[t.script] },
                script: t.script,
                kills_self: kills,
                frozen_by: all_sites
                    .iter()
                    .copied()
                    .filter(|s| !own.contains(s))
                    .collect(),
                owner_test: if pooled { own.clone() } else { Vec::new() },
                sites_by_emit: if branch {
                    Vec::new()
                } else {
                    facts.sites_by_emit[t.script].clone()
                },
                sites: if branch { Vec::new() } else { own },
                place: t.place,
                rejoin: if branch {
                    let owner = match o {
                        OwnerKey::Kind(k) => ScriptOwner::Kind(k),
                        OwnerKey::Scene(s) => ScriptOwner::Scene(s),
                    };
                    m.branch_parent(owner, j)
                } else {
                    None
                },
            }
        };
    let walks = Walks {
        m: &m,
        statics: &statics,
        facts: &facts,
        trails: &trails,
        code: &code,
        slots: &union.slots,
    };
    let anims = crate::anims::all(&m)?;
    let kinds: Vec<Kind> = (0..m.kinds.len())
        .map(|k| {
            let r = &kind_records[k];
            let trails = (0..m.kind_trails[k].len())
                .map(|j| {
                    let o = OwnerKey::Kind(k);
                    let (shape, link) = (facts.kind_shapes[k][j], facts.kind_links[k][j]);
                    make_trail(o, j, shape, r.offsets[j], link, facts.kind_kills[k][j])
                })
                .collect();
            Kind {
                name: kind_names[k].clone(),
                id: k as u8 + 1,
                record_size: r.end,
                fields: statics.kind_lir_fields[k].clone(),
                trails,
                frame_offset: r.end,
                frame_size: 0,
                hitbox: crate::model::hitbox(&m.p.kinds[m.kinds[k].index()]),
                anims: anims[k].clone(),
                walk: walks.kind_walk(k),
            }
        })
        .collect();
    if kinds.len() > 63 {
        return Err(LowerError::Unsupported {
            what: "more than 63 actor kinds".into(),
            at: String::new(),
        });
    }
    let mut symbols: Vec<Symbol> = statics.words.clone();
    let mut scene_maps = crate::scene_maps::scene_maps(&m, &statics, &shown, profile)?;
    let scenes: Vec<Scene> = (0..m.scenes.len())
        .map(|s| {
            let r = &scene_records[s];
            let name = m.p.scenes[m.scenes[s].index()].name.clone();
            symbols.push(Symbol {
                name: format!("wScene_{name}"),
                address: union.start,
                bytes: r.end,
            });
            let groups: Vec<usize> = (0..statics.groups.len())
                .filter(|&g| statics.groups[g].scenes.contains(&s))
                .collect();
            let trails = (0..m.scene_trails[s].len())
                .map(|j| {
                    let (shape, link) = (facts.scene_shapes[s][j], facts.scene_links[s][j]);
                    make_trail(OwnerKey::Scene(s), j, shape, r.offsets[j], link, false)
                })
                .collect();
            Scene {
                name,
                id: s as u8,
                record: union.start,
                record_size: r.end,
                fields: statics.scene_lir_fields[s].clone(),
                trails,
                frame_offset: r.end,
                frame_size: 0,
                walk: walks.scene_walk(s, &groups),
                suspends: facts.scene_suspends[s],
                raise_marks: false,
                dispatches: walks.dispatches(s, &groups),
                hits: walks.hits(s),
                clear_len: union.arm_len[s],
                map: scene_maps[s].take(),
                hud_rows: crate::settings::hud_rows(&m, s),
                groups,
            }
        })
        .collect();
    let scenes: Vec<Scene> = scenes
        .into_iter()
        .map(|mut s| {
            s.raise_marks = s.dispatches.iter().flat_map(|d| &d.entries).any(|e| e.mark);
            s
        })
        .collect();
    symbols.extend(union.symbols.iter().cloned());
    symbols.append(&mut spill_symbols);
    let (texts, font) = crate::glyphs::number(&literals, &code)?;
    let shadows = crate::scene_maps::shadows(&shown, &union.shadows);
    let logs = crate::edit_logs::placed_logs(&m, &statics)?;
    let (maps, map_tiles) = crate::maps::maps(m.p, &shadows, &logs, font.len())?;
    let sprites = crate::sprites::place(&m, art, font.len() + map_tiles, profile)?;
    let draws = sprites.is_some() || shown.iter().any(Option::is_some);
    let (queue, end) = crate::glyphs::queue(&code, profile, &mut symbols, end, draws)?;
    let end = crate::sprites::shadow_oam(sprites.as_ref(), profile, &mut symbols, end)?;
    symbols.sort_by_key(|s| s.address);
    let groups = statics
        .groups
        .iter()
        .zip(&union.slots)
        .map(|(g, slots)| SlotGroup {
            kind: g.kind,
            pool: g.pool.map(|p| m.p.pools[p.index()].name.clone()),
            slots: slots.clone(),
            first_index: g.first_index,
            scenes: g.scenes.clone(),
        })
        .collect();
    let suspend_sites = (0..site_count)
        .map(|i| SuspendSite {
            bit: i as u8,
            others: true,
            script: code.iter().position(|c| c.sites.contains(&i)).unwrap_or(0),
            pooled: site_pooled[i],
        })
        .collect();
    let mut routines =
        crate::routines::finish(&m, &statics, code.split_off(owners.len()), &routine_ids);
    if let (Some(s), Some((c, _))) = (sound.as_mut(), player) {
        s.effects = Some(routines.len());
        routines.push(lir::Routine {
            name: "sound effects".into(),
            entry: c.entry,
            blocks: c.blocks,
            frame: None,
        });
    }
    let scripts = code
        .into_iter()
        .zip(&owners)
        .map(|(c, &(okey, j, _, owner))| {
            let owner_name = match okey {
                OwnerKey::Kind(k) => kind_names[k].clone(),
                OwnerKey::Scene(s) => m.p.scenes[m.scenes[s].index()].name.clone(),
            };
            let t = src(okey, j);
            let same = |x: &TrailSrc<'_>| x.name == t.name;
            let siblings = match okey {
                OwnerKey::Kind(k) => m.kind_trails[k][..j].iter().filter(|x| same(x)).count(),
                OwnerKey::Scene(s) => m.scene_trails[s][..j].iter().filter(|x| same(x)).count(),
            };
            let name = match siblings {
                0 => format!("{owner_name}.{}", t.name),
                n => format!("{owner_name}.{}#{}", t.name, n + 1),
            };
            lir::Script {
                name,
                owner,
                trail: j,
                entry: c.entry,
                blocks: c.blocks,
            }
        })
        .collect();
    Ok(lir::Program {
        edition: m.p.game.as_ref().and_then(|g| g.edition).unwrap_or(1),
        target: target.name().to_owned(),
        memory: lir::Memory {
            symbols,
            union_start: union.start,
            union_len: union.len,
            end,
        },
        vars: statics.var_fields.clone(),
        events: m
            .events
            .iter()
            .map(|e| m.p.events[e.index()].name.clone())
            .collect(),
        kinds,
        scenes,
        groups,
        scripts,
        routines,
        suspend_sites,
        start: m.p.start.map_or(0, |s| m.scene_ix(s)),
        phase4_place: facts.phase4,
        texts,
        font,
        queue,
        sprites,
        maps,
        tables,
        sound,
        camera,
        cartridge: lir::Cartridge::of(m.p.game.as_ref()),
    })
}
