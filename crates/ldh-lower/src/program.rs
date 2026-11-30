//! The lowering's order: the walk-ordered model, the static words and
//! fields, each trail's code, the analysis, the records and the union,
//! then the walks and dispatches (lib.rs ▸ [`crate::lower`]).

use ldh_ir::ast;
use ldh_ir::lir::{
    self, Idle, Kind, Scene, ScriptOwner, Shape, SlotGroup, SuspendSite, Symbol, Trail, Trigger,
};

use crate::LowerError;
use crate::analysis::{self, OwnerKey, TrailRef, analyze};
use crate::memory::{self, records};
use crate::model::{Model, TrailSrc};
use crate::statics::{ACTOR_BASE, Statics, UnionAlign};
use crate::trail_code::lower_trail;
use crate::walk::Walks;

pub(crate) fn lower(
    checked: &ldh_check::Checked<'_>,
    host: &crate::HostArt<'_>,
) -> Result<lir::Program, LowerError> {
    lower_with(checked, host, &crate::Options::default())
}

pub(crate) fn lower_with(
    checked: &ldh_check::Checked<'_>,
    host: &crate::HostArt<'_>,
    options: &crate::Options,
) -> Result<lir::Program, LowerError> {
    // A stored text's size is the widest template's copies, met only as
    // code is lowered: a first pass with none learns it, and a second
    // lays every text place out with it (text_store.rs). Each pass asks
    // for no less than the last, so this ends.
    //
    // Likewise the scene union's start: a scene's record size is known
    // only once its trails are lowered, so each pass judges, from its own
    // statics' 16-byte start, whether the biggest arm would cross a page
    // from there, and a pass that took the other alignment is lowered
    // again with this one (statics.rs ▸ `UnionAlign`). Once the text
    // layout is settled the statics and the records no longer depend on
    // the alignment, so the next pass agrees with itself and this ends.
    // A pass on a stale text layout may ask for `Page` and a later one
    // take it back (review rv247 F2).
    //
    // And the shared tasks (shares.rs): a pass shares the pairs the passes
    // before it found crossing the threshold, and one that finds more is
    // lowered again with them. The set only grows, so this ends too; a
    // program none of whose pairs crosses is lowered as with no sharing.
    // And the cursors, where no declaration asks for them but the code
    // does (indexed.rs): the pass that met such code ends there, and the
    // program is lowered again with them. They are only ever added, so
    // this ends.
    // And the locals a computed index reaches, which a temporary cannot
    // hold: the pass that met them lists them, and the program is lowered
    // again with their storage (held.rs). They are only ever added too.
    let mut cursors = false;
    let mut held: Vec<crate::held::HeldLocal> = Vec::new();
    let mut layout = crate::text_store::Layout::default();
    let mut align = UnionAlign::default();
    let mut shares = crate::shares::Shares::new();
    loop {
        crate::text_store::set_layout(layout);
        // A pass that fails before it judges the union keeps its own.
        let mut want = align;
        let mut crossing = Vec::new();
        let pass = Pass {
            shares: &shares,
            share_ops: options.share_ops,
            cursors,
            held: &held,
        };
        crate::indexed::take_missed();
        crate::held::take_wanted();
        let lowered = lower_once(checked, host, align, &mut want, pass, &mut crossing);
        let need = crate::text_store::needed();
        let next = crate::text_store::Layout {
            copy: layout.copy.max(need.copy),
            stages: layout.stages.max(need.stages),
            wrapped: layout.wrapped || need.wrapped,
        };
        let missed = crate::indexed::take_missed();
        let mut wanted = crate::held::take_wanted();
        wanted.retain(|w| !held.iter().any(|h| h.same_place(w)));
        if next == layout && want == align && crossing.is_empty() && !missed && wanted.is_empty() {
            return lowered;
        }
        for w in wanted {
            if !held.iter().any(|h| h.same_place(&w)) {
                held.push(w);
            }
        }
        cursors |= missed;
        shares.extend(crossing);
        layout = next;
        align = want;
    }
}

/// What one pass shares, and the threshold it measures the rest by.
#[derive(Clone, Copy)]
struct Pass<'s> {
    shares: &'s crate::shares::Shares,
    share_ops: usize,
    /// Lay the cursors out whatever the declarations say.
    cursors: bool,
    /// The locals to keep in their owners' records (held.rs).
    held: &'s [crate::held::HeldLocal],
}

/// One lowering with the union started by `align`; `want` is set to the
/// alignment this pass's records ask for: [`UnionAlign::Page`] where the
/// biggest scene arm would cross a page from the 16-byte start, else
/// [`UnionAlign::Owner`]. A pass whose `align` differs ends there.
fn lower_once(
    checked: &ldh_check::Checked<'_>,
    host: &crate::HostArt<'_>,
    align: UnionAlign,
    want: &mut UnionAlign,
    pass: Pass<'_>,
    crossing: &mut Vec<crate::shares::Pair>,
) -> Result<lir::Program, LowerError> {
    let crate::HostArt {
        sheets: art,
        parts,
        pictures: picture_art,
        fonts: font_art,
        palettes: palette_art,
        tilesets: tileset_art,
    } = *host;
    let rewritten = checked.runnable().and_then(crate::for_arrays::rewrite);
    let m = match &rewritten {
        Some((p, walks)) => Model::over(checked, p, walks, pass.shares)?,
        None => {
            let p = checked.runnable().ok_or(LowerError::NotRunnable)?;
            Model::over(checked, p, &Default::default(), pass.shares)?
        }
    };
    // The wide text leaves (question 996 (a)): every type a saved var
    // reaches that holds text.
    crate::composite::set_wide(m.p);
    crate::saves::refuse_unsaveable(&m)?;
    crate::seamless::refuse_unbuilt(&m)?;
    let target = m.p.game.as_ref().map_or(ast::Target::Dmg, |g| g.target);
    let profile = target.profile();
    let page = profile.ram_page;
    let shown = crate::scene_maps::shown_all(&m, profile)?;
    let windows = crate::text_box::windows(&m)?;
    // A kind no scene can spawn has no trails (model.rs), so every spawn
    // the code lowering meets has a slot group (code_waits.rs ▸ spawn).
    let statics = Statics::new(&m, page, profile.wram, align, pass.cursors, pass.held)?;
    let camera = (statics.camera.as_ref())
        .map(|_| crate::camera::camera(&m, profile, &shown))
        .transpose()?;
    let kind_base = analysis::kind_bases(&m)?;

    let mut site_count = 0;
    let mut site_pooled = Vec::new();
    let mut literals = crate::text::Literals::default();
    literals.var_art = font_art.to_vec();
    crate::text_statics::register_statics(&m, &statics, &mut literals)?;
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
    let voices = crate::voices::stops(
        &m,
        &statics,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?;
    let has_voices = voices.is_some();
    code.extend(voices);
    // Power-on's computed starts, lowered with the trails so the `fn`s
    // they call are lowered as routines (power_on.rs).
    let power_on = crate::power_on::code(
        &m,
        &statics,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?;
    let has_power_on = power_on.is_some();
    code.extend(power_on);
    // Each owner's computed field defaults, likewise (field_defaults.rs).
    let (default_owners, default_code): (Vec<ScriptOwner>, Vec<_>) = crate::field_defaults::code(
        &m,
        &statics,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?
    .into_iter()
    .unzip();
    code.extend(default_code);
    // Each scene's raster fill, likewise (raster.rs).
    let fill_scenes: Vec<Option<usize>> = {
        let fills = crate::raster_fill::fills(
            &m,
            &statics,
            &mut site_count,
            &mut site_pooled,
            &mut literals,
        )?;
        let mut n = 0;
        let marks = fills
            .iter()
            .map(|f| {
                f.as_ref().map(|_| {
                    n += 1;
                    n - 1
                })
            })
            .collect();
        code.extend(fills.into_iter().flatten());
        marks
    };
    let fill_count = fill_scenes.iter().flatten().count();
    let routine_ids = crate::routines::lower_all(
        &m,
        &statics,
        &mut code,
        &mut site_count,
        &mut site_pooled,
        &mut literals,
    )?;
    let mut player = player_tables.map(|t| (code.remove(owners.len()), t));
    let voices = has_voices.then(|| code.remove(owners.len()));
    // The power-on code goes last, past the routines, so the passes over
    // all code (tables, spills, glyphs) reach it, until it is a routine.
    // So do the defaults' codes, after it.
    let lifted = usize::from(has_power_on) + default_owners.len() + fill_count;
    for _ in 0..lifted {
        let c = code.remove(owners.len());
        code.push(c);
    }
    let mut tables = crate::arrays::number_tables(m.p, m.refs, &mut code, &mut literals.descs)?;
    if let Some((c, own)) = player.as_mut() {
        crate::arrays::move_tables(c, tables.len());
        tables.append(own);
    }
    let mut sound = crate::effects::sound(m.p, &statics)?;
    if let Some(s) = sound.as_mut() {
        s.wave = crate::voices::wave(&m);
    }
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
    let shadow_bytes = crate::scene_maps::shadow_bytes(&m, &statics.power_on);
    // A union past WRAM is refused as an overrun by `memory::union`
    // before any page question.
    let biggest = scene_sizes.iter().copied().max().unwrap_or(1);
    let fits_wram =
        u32::from(statics.union_start) + u32::from(biggest) <= u32::from(profile.wram.end()) + 1;
    if fits_wram && biggest > page && !memory::arm_fits(statics.union_start, biggest, page) {
        let si = scene_sizes.iter().position(|&n| n == biggest).unwrap_or(0);
        return Err(LowerError::Unsupported {
            what: format!("a scene record of {biggest} bytes, past a page"),
            at: m.at(&m.p.scenes[m.scenes[si].index()].origin),
        });
    }
    *want = if memory::arm_fits(statics.owner_start, biggest, page) {
        UnionAlign::Owner
    } else {
        UnionAlign::Page
    };
    if *want != align {
        return Err(LowerError::Internal(
            "the union's alignment changed; the next pass takes the new one".into(),
        ));
    }
    let arm_canvases: Vec<memory::ArmCanvas<'_>> = (statics.canvases.iter())
        .filter_map(|e| {
            Some(memory::ArmCanvas {
                scene: e.scene?,
                name: &e.name,
                buffer: e.buffer_bytes(),
                dirty: e.dirty_bytes(),
            })
        })
        .collect();
    let union = memory::union(
        &statics,
        &scene_sizes,
        &shadow_bytes,
        &arm_canvases,
        crate::statics::Pages::of(page, profile.wram).half,
        &kind_sizes,
        &kind_names,
        page,
        profile.wram.end(),
    )?;
    crate::memory::place_singles(&mut code, &union.slots);
    let mut end = union.start + union.len;
    let mut spill_symbols = Vec::new();
    crate::spills::place_spills(
        &mut code,
        &mut end,
        crate::statics::Pages::of(page, profile.wram),
        &mut spill_symbols,
    )?;
    if u32::from(end) + u32::from(profile.stack_bytes) > u32::from(profile.wram.end()) + 1 {
        return Err(crate::statics::overrun());
    }

    let all_sites: Vec<usize> = (0..site_count).collect();
    // A named site freezes the kinds it names only (named_sites.rs).
    let named: Vec<(usize, Vec<usize>)> = code
        .iter()
        .flat_map(|c| c.named_sites.iter().cloned())
        .collect();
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
            let kind = match o {
                OwnerKey::Kind(k) => Some(k),
                OwnerKey::Scene(_) => None,
            };
            let freezes = |s: &usize| crate::named_sites::freezes_owner(&named, *s, kind);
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
                    .filter(|s| !own.contains(s) && freezes(s))
                    .collect(),
                owner_test: if pooled {
                    own.iter().copied().filter(freezes).collect()
                } else {
                    Vec::new()
                },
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
                abort: if branch { None } else { code[t.script].abort },
                track: if branch { None } else { code[t.script].track },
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
            let trails: Vec<Trail> = (0..m.kind_trails[k].len())
                .map(|j| {
                    let o = OwnerKey::Kind(k);
                    let (shape, link) = (facts.kind_shapes[k][j], facts.kind_links[k][j]);
                    make_trail(o, j, shape, r.offsets[j], link, facts.kind_kills[k][j])
                })
                .collect();
            // The animation freezes as the interpreter's `anim_step` does:
            // by every site that freezes the kind except those of its
            // `main`, whose issuer keeps animating (a pool's other slots
            // do not: the owner test).
            let main = trails.iter().find(|t| t.name == "main");
            let anim_frozen_by = match main {
                Some(t) => t.frozen_by.clone(),
                None => all_sites
                    .iter()
                    .copied()
                    .filter(|s| crate::named_sites::freezes_owner(&named, *s, Some(k)))
                    .collect(),
            };
            let anim_owner_test = main.map(|t| t.owner_test.clone()).unwrap_or_default();
            Kind {
                anim_frozen_by,
                anim_owner_test,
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
                hud_rows: windows[s].hud_top,
                window_rows: windows[s].rows,
                cycle: None,
                groups,
            }
        })
        .collect();
    let mut scenes: Vec<Scene> = scenes
        .into_iter()
        .map(|mut s| {
            s.raise_marks = s.dispatches.iter().flat_map(|d| &d.entries).any(|e| e.mark);
            s
        })
        .collect();
    symbols.extend(union.symbols.iter().cloned());
    symbols.append(&mut spill_symbols);
    crate::stored_says::fill_stored_says(&m, &mut literals)?;
    let game_font =
        (m.p.game.as_ref().and_then(|g| g.font)).map(|f| m.p.assets[f.index()].name.as_str());
    let declared: Vec<String> = (literals.declared.iter())
        .map(|f| m.p.assets[f.index()].name.clone())
        .collect();
    let crate::glyphs::Numbered {
        texts,
        font,
        runs: mut fonts,
    } = crate::glyphs::number(&literals, &code, game_font, &declared)?;
    crate::glyphs::tiles(&mut fonts, &font, font_art);
    // A variable font's owned tiles, right after the glyphs, so a program
    // with none places every later tile where it did (var_says.rs).
    let (var_fonts, owned) = crate::var_says::owned(&literals, font.len())?;
    let glyphs = font.len() + owned.map_or(0, |o| usize::from(o.len));
    let shadows = crate::scene_maps::shadows(&m, &statics, &shown, &union.shadows)?;
    let logs = crate::edit_logs::placed_logs(&m, &statics)?;
    // The tilesets' slots, scoped to scenes once they total more than the
    // background holds (ldh-ir tile_slots.rs).
    let tile_base = usize::from(lir::FIRST_GLYPH) + glyphs;
    let slots =
        ldh_ir::tile_slots::place(m.p, tile_base).map_err(|e| crate::maps::slot_error(m.p, &e))?;
    let (maps, tile_runs) =
        crate::maps::maps(m.p, &shadows, &logs, tile_base, &slots, tileset_art)?;
    let map_tiles = slots.width;
    let tile_scopes = crate::maps::scopes(&m, tile_base, &slots, &tile_runs);
    let anim_tiles = crate::animtiles::lir(&m, &maps, &tile_runs)?;
    let sprites = crate::sprites::place(&m, &statics, art, parts, profile)?;
    // The pictures a `blit` draws, past the maps' tiles: background ids,
    // which the objects' block does not touch (blits.rs).
    let tile_bytes = usize::from(profile.vram.tile_bytes);
    let pictures_from = usize::from(lir::FIRST_GLYPH) + glyphs + map_tiles;
    let pictures = crate::blits::place(m.p, &code, picture_art, pictures_from, tile_bytes)?;
    // The canvases' tile slots, past the pictures' (canvases.rs).
    let canvases_from = (pictures.iter())
        .map(|p| usize::from(p.first_tile) + p.tiles.len() / tile_bytes)
        .fold(pictures_from, usize::max);
    let canvases = crate::canvases::lir(&statics.canvases, &union.canvases, canvases_from)?;
    let background_end = canvases
        .iter()
        .map(|c| usize::from(c.first_tile) + usize::from(c.tiles()))
        .fold(canvases_from, usize::max);
    crate::sprites::share_ids(sprites.as_ref(), background_end, profile)?;
    let stamps = crate::stamps::place(m.p, art)?;
    let saves = crate::saves::saves(&m, &statics, &canvases)?;
    let mut pictures = pictures;
    pictures.extend(crate::canvases::pictures(&canvases));
    // A camera publishes SCX and SCY with each frame (06 ▸ Interrupts
    // step 2), which only the write queue's layer does (review rv147 F2).
    // A seamless change's runtime keeps its state as frames publish
    // (ldh-gb seamless.asm), so it needs the queue's layer too.
    let draws = sprites.is_some()
        || shown.iter().any(Option::is_some)
        || camera.is_some()
        || crate::seamless::any(&m)
        || crate::raster::any(&m)
        // `bg.pal` publishes BGP with the frame, as a camera's scroll does.
        || crate::bg_pal::any(&m)
        // A canvas's tiles go through the queue (canvases.rs).
        || !canvases.is_empty();
    let (queue, end) = crate::glyphs::queue(
        &code,
        profile,
        &mut symbols,
        end,
        draws,
        crate::composite::saved_holds_text(m.p),
    )?;
    let end = crate::sprites::shadow_oam(sprites.as_ref(), profile, &mut symbols, end)?;
    crate::sprite_cycle::attach(&m, &statics, sprites.as_ref(), &mut scenes)?;
    let end = crate::sprite_cycle::place(&scenes, &mut symbols, end);
    let end = crate::wait_slots::place(
        &mut literals.waits,
        &literals.wait_keys,
        profile,
        &mut symbols,
        end,
        &|o| m.at(o),
    )?;
    let end = crate::saves::place_words(
        &code,
        profile,
        &mut symbols,
        end,
        crate::composite::saved_holds_text(m.p),
    )?;
    let end = if crate::raster::any(&m) {
        let scenes = (0..m.scenes.len())
            .map(|s| crate::raster::schedule(&m, s))
            .collect::<Result<Vec<_>, _>>()?;
        crate::raster::place_pages(
            crate::raster::axes(&scenes),
            &mut symbols,
            end,
            profile.wram.end(),
            profile.stack_bytes,
        )?
    } else {
        end
    };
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
            order: g.order,
        })
        .collect();
    let suspend_sites = (0..site_count)
        .map(|i| SuspendSite {
            bit: i as u8,
            others: crate::named_sites::freezes(&named, i).is_none(),
            script: code.iter().position(|c| c.sites.contains(&i)).unwrap_or(0),
            pooled: site_pooled[i],
        })
        .collect();
    let fills_code = code.split_off(code.len() - fill_count);
    let defaults_code = code.split_off(code.len() - default_owners.len());
    let power_on = if has_power_on { code.pop() } else { None };
    let mut routines =
        crate::routines::finish(&m, &statics, code.split_off(owners.len()), &routine_ids);
    let power_on = power_on.map(|c| {
        routines.push(lir::Routine {
            name: "power-on starts".into(),
            entry: c.entry,
            blocks: c.blocks,
            frame: None,
            first_ptr: None,
        });
        routines.len() - 1
    });
    let mut field_defaults = Vec::new();
    for (owner, c) in default_owners.into_iter().zip(defaults_code) {
        let name = match owner {
            ScriptOwner::Kind(k) => &kind_names[k],
            ScriptOwner::Scene(s) => &m.p.scenes[m.scenes[s].index()].name,
        };
        field_defaults.push(lir::FieldDefaults {
            owner,
            routine: routines.len(),
        });
        routines.push(lir::Routine {
            name: format!("{name} defaults"),
            entry: c.entry,
            blocks: c.blocks,
            frame: None,
            first_ptr: None,
        });
    }
    let raster = if fill_count == 0 {
        None
    } else {
        let mut fills_code = fills_code.into_iter();
        let mut fills = Vec::new();
        for (s, f) in fill_scenes.iter().enumerate() {
            fills.push(f.map(|_| {
                let c = fills_code.next().expect("one code per fill");
                routines.push(lir::Routine {
                    name: format!("{} raster fill", m.p.scenes[m.scenes[s].index()].name),
                    entry: c.entry,
                    blocks: c.blocks,
                    frame: None,
                    first_ptr: None,
                });
                routines.len() - 1
            }));
        }
        let scenes = (0..m.scenes.len())
            .map(|s| crate::raster::schedule(&m, s))
            .collect::<Result<Vec<_>, _>>()?;
        Some(lir::Raster {
            axes: crate::raster::axes(&scenes),
            scenes,
            fills,
        })
    };
    if let (Some(s), Some((c, _))) = (sound.as_mut(), player) {
        s.effects = Some(routines.len());
        routines.push(lir::Routine {
            name: "sound effects".into(),
            entry: c.entry,
            blocks: c.blocks,
            frame: None,
            first_ptr: None,
        });
    }
    if let (Some(s), Some(c)) = (sound.as_mut(), voices) {
        s.voices = Some(routines.len());
        routines.push(lir::Routine {
            name: "scene voices".into(),
            entry: c.entry,
            blocks: c.blocks,
            frame: None,
            first_ptr: None,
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
    let mut program = lir::Program {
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
        power_on,
        suspend_sites,
        start: m.p.start.map_or(0, |s| m.scene_ix(s)),
        phase4_place: facts.phase4,
        texts,
        text_descs: std::mem::take(&mut literals.descs),
        font,
        fonts,
        var_fonts,
        owned,
        queue,
        sprites,
        maps,
        tile_runs,
        tile_scopes,
        anim_tiles,
        pictures,
        canvases,
        stamps,
        palettes: crate::bg_pal::palettes(&m, palette_art),
        tables,
        sound,
        camera,
        cartridge: lir::Cartridge::of(m.p.game.as_ref()),
        text_waits: literals.waits,
        saves,
        scene_clears: crate::ends::scene_clears(&m, &statics),
        crossing: Vec::new(),
        field_defaults,
        raster,
        looks: Vec::new(),
        songs: crate::songs::songs(m.p),
    };
    program.looks = crate::sprite_looks::looks(m.p, &program.memory);
    program.crossing = crate::crossing::crossing(&program, &statics);
    crate::songs::place_driver(&mut program, profile, crate::songs::first_at(&m))?;
    crate::kernel_words::place(&mut program, profile)?;
    // The game font's glyphs are the save table's (question 996 (a)): two
    // whose codes collide would restore one as the other. The table is
    // emitted only when the program's code saves (ldh-gb saves.rs, from
    // the same `saves_code`), so only a program whose saved set holds text
    // and whose code saves is refused (review rv226 F4, rv230 F2).
    if program.saves_code() && crate::composite::saved_holds_text(m.p) {
        let game = ldh_ir::sav::game_glyphs(&program.font, &program.fonts);
        crate::saves::check_codes(game, crate::saves::saved_text_at(&m))?;
    }
    *crossing = crate::shares::crossing(&m, &m.measured.borrow(), pass.shares, pass.share_ops);
    Ok(program)
}
