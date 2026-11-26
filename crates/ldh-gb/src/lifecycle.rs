//! The runtime routines patterns.md §10 leaves to the backend, specialized
//! to the program: start-up's program part (`ProgramInit`), the per-tick
//! scene dispatch (`TickScene`), each group's `__spawn`, the phase-5
//! lifecycle pass, the scene change and phase 4.

use ldh_ir::lir::{Field, Idle, Program, Script, ScriptOwner, Shape, Trail};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::walk::site_bytes;

/// One byte a record starts with: a number, or half of a label.
enum Init {
    Byte(u8),
    High(String),
    Low(String),
}

impl Init {
    fn operand(&self) -> String {
        match self {
            Init::Byte(b) => b.to_string(),
            Init::High(l) => format!("HIGH({l})"),
            Init::Low(l) => format!("LOW({l})"),
        }
    }
}

/// The non-zero bytes an owner record starts with: its fields' start
/// values, and each record's idle value (patterns.md §8 ▸ Idle trail
/// values), by offset.
fn record_init(p: &Program, fields: &[Field], trails: &[Trail]) -> Vec<(u16, Init)> {
    let mut out = Vec::new();
    // A union payload field's view starts nothing: its bytes are the
    // payload's own fields.
    for f in fields.iter().filter(|f| f.when.is_none()) {
        for i in 0..f.ty.bytes() as u16 {
            let b = ((f.start >> (8 * i)) & 0xFF) as u8;
            if b != 0 {
                out.push((f.offset + i, Init::Byte(b)));
            }
        }
    }
    for t in trails {
        let Some(rec) = t.record else { continue };
        let script = &p.scripts[t.script];
        let at = if t.shape == Shape::T { rec + 2 } else { rec };
        match t.idle {
            Idle::None | Idle::Null => {}
            Idle::Block(b) => {
                let l = crate::label(t.script, b);
                out.push((at, Init::High(l.clone())));
                out.push((at + 1, Init::Low(l)));
            }
            Idle::Timer(n) => {
                let l = crate::label(t.script, script.entry);
                for (i, b) in n.to_le_bytes().into_iter().enumerate() {
                    if b != 0 {
                        out.push((rec + i as u16, Init::Byte(b)));
                    }
                }
                out.push((at, Init::High(l.clone())));
                out.push((at + 1, Init::Low(l)));
            }
        }
    }
    out
}

fn store_inits(a: &mut Asm, base: u16, inits: &[(u16, Init)]) {
    for (off, v) in inits {
        a.op(format!("ld a, {}", v.operand()));
        a.op(format!("ld [{}], a", hex(base + off)));
    }
}

/// A jump on `[wScene]` to `<prefix><scene>`.
pub(crate) fn scene_switch(a: &mut Asm, p: &Program, prefix: &str) {
    for si in 0..p.scenes.len() {
        a.op(format!("cp {si}"));
        a.op(format!("jp z, {prefix}{si}"));
    }
    a.op("ret");
}

pub fn program_init(a: &mut Asm, p: &Program) {
    a.label("ProgramInit");
    // The declared fonts' and the tilesets' tiles, the display still off (runtime.asm calls
    // ProgramInit before it turns the LCD on).
    crate::fonts::init(a, p);
    crate::tilesets::init(a, p);
    if p.memory.symbol("wRaisedH").is_some() {
        a.op("ld a, $FF");
        a.op("ld [wRaisedH], a");
        a.op("ld [wRaisedH + 1], a");
    }
    for s in p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wEv_"))
    {
        a.op("ld a, $C3");
        a.op(format!("ld [{}], a", s.name));
    }
    store_inits(a, 0, &record_init(p, &p.vars, &[]));
    // The starts the lowering could not fold, computed over the image
    // (04 ▸ Power-on), a banked routine through its trampoline.
    if let Some(r) = p.power_on {
        a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
    }
    a.op(format!("ld a, {}", p.start));
    a.op("jp SceneStart");

    a.label("TickScene");
    a.op("ld a, [wScene]");
    scene_switch(a, p, "Tick_");

    a.label("Phase5");
    a.op("ld a, [wScene]");
    scene_switch(a, p, "P5_");

    // Every scene start, a restart included, bumps `wSceneStarts`, so
    // `ldh measure` can exempt a tick the scene byte alone does not show
    // (04 §3; review rv116 F1). `A` holds the scene; `HL` is free here.
    a.label("SceneStart");
    let carried = a.fresh();
    a.op("ld hl, wSceneStarts");
    a.op("inc [hl]");
    a.op(format!("jr nz, {carried}"));
    a.op("inc hl");
    a.op("inc [hl]");
    a.label(carried);
    // A `var`'s references read `none` in the new scene (patterns.md
    // Errata 161). `A` still holds the scene.
    if !p.scene_clears.is_empty() {
        a.op("ld b, a");
        a.op("xor a");
        for &at in &p.scene_clears {
            a.op(format!("ld [{}], a", hex(at)));
            a.op(format!("ld [{}], a", hex(at + 1)));
        }
        a.op("ld a, b");
    }
    scene_switch(a, p, "SceneStart_");
}

/// `Tick_<s>`: phase 3, RAISE_UNMARK where the dispatch marks, phase 4.
pub fn tick(a: &mut Asm, p: &Program, si: usize) {
    let s = &p.scenes[si];
    a.label(format!("Tick_{si}"));
    a.op(format!("call P3_{si}"));
    if s.raise_marks {
        let d = a.fresh();
        a.op("ld a, [wRaisedH + 1]");
        a.op("inc a");
        a.op(format!("jr z, {d}"));
        a.op("call RaiseUnmark");
        a.label(d);
    }
    if !s.hits.is_empty() {
        a.op(format!("jp P4_{si}"));
    } else {
        a.op("ret");
    }
}

/// `Spawn_G<g>`: the first free slot reserved and started, `HL` its base,
/// or `HL` = 0 when every slot is taken (K3's `__spawn`).
pub fn spawn(a: &mut Asm, p: &Program, g: usize) {
    let group = &p.groups[g];
    let kind = &p.kinds[group.kind];
    a.label(format!("Spawn_G{g}"));
    for (i, slot) in group.slots.iter().enumerate() {
        a.op(format!("ld a, [{}]", hex(*slot)));
        a.op("and a");
        a.op(format!("jp z, Spawn_G{g}_{i}"));
    }
    a.op("ld hl, 0");
    a.op("ret");
    let inits = record_init(p, &kind.fields, &kind.trails);
    for (i, &slot) in group.slots.iter().enumerate() {
        a.label(format!("Spawn_G{g}_{i}"));
        a.op(format!("ld a, {}", kind.id | 0x80));
        a.op(format!("ld [{}], a", hex(slot)));
        let z = a.fresh();
        a.op(format!("ld hl, {}", hex(slot + 2)));
        a.op(format!("ld b, {}", kind.record_size - 2));
        a.op("xor a");
        a.label(&z);
        a.op("ld [hl+], a");
        a.op("dec b");
        a.op(format!("jr nz, {z}"));
        store_inits(a, slot, &inits);
        crate::recycle::append(a, group, i);
        // The defaults the lowering could not fold, run as the new slot
        // (its base in DE), before the spawner stores its arguments (04 ▸
        // 3 ▸ Spawn at the statement). The caller keeps its temporaries.
        if let Some(r) = p.defaults_of(ScriptOwner::Kind(group.kind)) {
            a.op("push de");
            a.op(format!("ld de, {}", hex(slot)));
            a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
            a.op("pop de");
        }
        a.op(format!("ld hl, {}", hex(slot)));
        a.op("ret");
    }
}

/// The suspend sites of kind `kind`'s scripts.
pub(crate) fn kind_sites(p: &Program, kind: usize) -> Vec<usize> {
    (0..p.suspend_sites.len())
        .filter(|&i| p.scripts[p.suspend_sites[i].script].owner == ScriptOwner::Kind(kind))
        .collect()
}

/// The bit of each of `sites` that the slot at `slot` issued cleared, as
/// its slot is freed (04 ▸ 5: a slot's death ends its suspensions); a
/// pooled site's only while `wSuspOwner` is that slot. A dies.
pub(crate) fn clear_sites(a: &mut Asm, p: &Program, sites: &[usize], slot: u16) {
    for &site in sites {
        let n = a.fresh();
        if p.suspend_sites[site].pooled {
            a.op("ld a, [wSuspOwner]");
            a.op(format!("cp LOW({})", hex(slot)));
            a.op(format!("jr nz, {n}"));
            a.op("ld a, [wSuspOwner + 1]");
            a.op(format!("cp HIGH({})", hex(slot)));
            a.op(format!("jr nz, {n}"));
        }
        for (byte, mask) in site_bytes(p, &[site]) {
            a.op(format!("ld a, [wSuspend + {byte}]"));
            a.op(format!("and {}", !mask));
            a.op(format!("ld [wSuspend + {byte}], a"));
        }
        a.label(n);
    }
}

/// `P5_<s>`: each slot's pending kill freed (its generation bumped, and
/// the bit of every suspend site it is inside cleared) or its spawn made
/// live, then a pending `goto` applied.
pub fn phase5(a: &mut Asm, p: &Program, si: usize) {
    a.label(format!("P5_{si}"));
    // Spawn points' despawns are kills, marked before they apply, and the
    // points entering the band spawn after (points.rs).
    crate::points::phase5_despawn(a, p, si);
    for &g in &p.scenes[si].groups {
        let group = &p.groups[g];
        let sites = kind_sites(p, group.kind);
        let aborts = crate::races::trails_aborted(&p.kinds[group.kind].trails);
        let jump = if aborts.is_empty() { "jr" } else { "jp" };
        for (i, &slot) in group.slots.iter().enumerate() {
            let (nk, d) = (a.fresh(), a.fresh());
            a.op(format!("ld hl, {}", hex(slot)));
            a.op("ld a, [hl]");
            a.op("bit 6, a");
            a.op(format!("{jump} z, {nk}"));
            // The killed slot's trails are aborted as it is freed, their
            // `finally` bodies run (ldh-interp lifecycle.rs ▸ phase5).
            if !aborts.is_empty() {
                crate::races::abort_calls(a, &aborts, slot);
                a.op(format!("ld hl, {}", hex(slot)));
            }
            a.op("xor a");
            a.op("ld [hl+], a");
            a.op("inc [hl]");
            clear_sites(a, p, &sites, slot);
            crate::recycle::drop_freed(a, group, i);
            a.op(format!("{jump} {d}"));
            a.label(nk);
            a.op("res 7, [hl]");
            a.label(d);
        }
    }
    crate::points::phase5_advance(a, p, si);
    let seamless = crate::seamless::any(p);
    if seamless {
        // A fade out's tick counted, its last starting the scene
        // (seamless.asm ▸ SeamPhase5).
        a.op("call SeamPhase5");
    }
    a.op("ld a, [wNextScene]");
    a.op("and a");
    a.op("ret z");
    a.op("dec a");
    a.op("ld c, a");
    a.op("xor a");
    a.op("ld [wNextScene], a");
    crate::races::scene_aborts(a, p, si);
    if p.queue.is_some() {
        let start = a.fresh();
        let parts = crate::parts::any(p);
        if seamless {
            // A seamless start has no implicit cut (seamless.asm ▸
            // SeamStart).
            a.op("call SeamStart");
            if parts {
                // Its parted sprites' waiting tiles kept where the new
                // scene holds them (parts.asm ▸ PartsSeamless).
                let cut = a.fresh();
                a.op(format!("jr z, {cut}"));
                a.op("call PartsSeamless");
                a.op(format!("jr {start}"));
                a.label(cut);
            } else {
                a.op(format!("jr nz, {start}"));
            }
        }
        // The scene start's implicit cut (04 §7 ▸ Scene start): the next
        // VBlank turns the LCD off, and the new scene's first tick runs
        // with it off (runtime.asm ▸ MainLoop).
        a.op("ld a, 1");
        a.op("ldh [hCutPending], a");
        if parts {
            // Every parted sprite loaded whole with the display off
            // (parts.asm ▸ PartsCut).
            a.op("call PartsCut");
        }
        if seamless {
            a.label(start);
        }
    }
    a.op("ld a, c");
    a.op("jp SceneStart");
}

/// `SceneStart_<s>` (patterns.md §10, Errata 8 to 10): the union cleared,
/// `wSuspend` zeroed by its own stores, each vector aimed at this scene's
/// dispatch, the scene record started with its main's resume at its
/// entry; nothing of the main runs here.
pub fn scene_start(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    let s = &p.scenes[si];
    a.label(format!("SceneStart_{si}"));
    if a.bank.banked() {
        // The scene's bank, mapped while it is current: its scripts are
        // there (patterns.md Errata 100). Phase 5 jumps here from ROM0,
        // with no script of the old scene on the stack.
        a.op(format!("ld a, {}", a.bank.scene_bank(si)));
        a.op("ldh [hCurBank], a");
        a.op("ld [rROMB0], a");
    }
    // The tile animation takes the scene over at its first tick that
    // started no scene (animtiles.asm).
    crate::animtiles::scene_start(a, p, si);
    a.op(format!("ld a, {si}"));
    a.op("ld [wScene], a");
    if s.cycle.is_some() && p.sprites.is_some() {
        // `sprites cycle`'s state resets at each scene start (04 §7 ▸
        // Sprites): the anchor, the cut, the flag and the distance.
        a.op("xor a");
        for i in 0..4 {
            a.op(format!("ld [wCycle + {i}], a"));
        }
    }
    if s.clear_len > 0 {
        let c = a.fresh();
        a.op(format!("ld hl, {}", hex(p.memory.union_start)));
        a.op(format!("ld bc, {}", s.clear_len));
        a.label(&c);
        a.op("xor a");
        a.op("ld [hl+], a");
        a.op("dec bc");
        a.op("ld a, b");
        a.op("or c");
        a.op(format!("jr nz, {c}"));
    }
    if let Some(w) = p.memory.symbol("wSuspend") {
        a.op("xor a");
        for i in 0..w.bytes {
            a.op(format!("ld [wSuspend + {i}], a"));
        }
    }
    for (e, name) in p.events.iter().enumerate() {
        let v = format!("wEv_{name}");
        if p.memory.symbol(&v).is_none() {
            continue;
        }
        let to = if s.dispatches.iter().any(|d| d.event == e) {
            crate::dispatch_label(si, e)
        } else {
            "NoDispatch".to_owned()
        };
        a.op(format!("ld a, LOW({to})"));
        a.op(format!("ld [{v} + 1], a"));
        a.op(format!("ld a, HIGH({to})"));
        a.op(format!("ld [{v} + 2], a"));
    }
    a.op(format!("ld a, {}", s.id));
    a.op(format!("ld [{}], a", hex(s.record)));
    store_inits(a, s.record, &record_init(p, &s.fields, &s.trails));
    // Its own canvases at ink 0 and the ones it names dirty, before its
    // fields' defaults (ldh-interp lifecycle.rs ▸ start_scene).
    crate::canvases::scene_start(a, p, si);
    // The camera at (0, 0) before the scene's fields start, so a default
    // reads it so (ldh-interp lifecycle.rs ▸ start_scene); its bound is
    // set after the map is chosen, below.
    if p.defaults_of(ScriptOwner::Scene(si)).is_some() {
        crate::camera::reset(a, p);
    }
    // The defaults the lowering could not fold, before the map's legend
    // spawns (ldh-interp lifecycle.rs ▸ start_scene). Its base in DE is
    // the record, as a scene's scripts' is.
    if let Some(r) = p.defaults_of(ScriptOwner::Scene(si)) {
        a.op("push de");
        a.op(format!("ld de, {}", hex(s.record)));
        a.op(format!("call {}", crate::banks::routine_target(a, p, r)));
        a.op("pop de");
    }
    crate::recycle::scene_start(a, p, si);
    crate::maps::scene_start(a, p, si)?;
    crate::hud::scene_start(a, p, si);
    crate::raster::scene_start(a, p, si);
    crate::camera::scene_start(a, p, si);
    crate::stream::scene_start(a, p, si);
    crate::cuts::scene_start(a, p);
    crate::fade::scene_start(a, p);
    crate::bg_pal::scene_start(a, p);
    crate::sound::scene_start(a, p);
    a.op("ret");
    Ok(())
}

/// `P4_<s>`, phase 4 (patterns.md §10): skipped while an `others` bit is
/// set; then each pair of the scene's slots in walk order whose kinds an
/// `on hit` joins, both slots passing F1's slot test and their boxes
/// overlapping strictly, enters the first side's handlers on the second,
/// then the second's on the first, as the interpreter's `collisions` does,
/// both slots tested again before each side and the owner's before each
/// later handler of a side, each entry behind its freeze and idle tests,
/// with `hOther` the other's slot (Errata 12; it was `hT6` = the other's
/// index, a temporary the handler's own expressions could overwrite).
pub fn phase4(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    let s = &p.scenes[si];
    if s.hits.is_empty() {
        return Ok(());
    }
    a.label(format!("P4_{si}"));
    let others: Vec<usize> = (0..p.suspend_sites.len())
        .filter(|&i| p.suspend_sites[i].others)
        .collect();
    if s.suspends {
        crate::walk::bits_test(a, p, &others, "ret nz");
    }
    // (kind, slot address, trace index) in walk order.
    let slots: Vec<(usize, u16, usize)> = s
        .groups
        .iter()
        .flat_map(|&g| {
            let group = &p.groups[g];
            (group.slots.iter().enumerate())
                .map(move |(n, &at)| (group.kind, at, group.first_index + n))
        })
        .collect();
    let joins = |x: usize, y: usize| s.hits.iter().any(|h| h.kind == x && h.target == y);
    for (i, &first) in slots.iter().enumerate() {
        for &second in &slots[i + 1..] {
            if !joins(first.0, second.0) && !joins(second.0, first.0) {
                continue;
            }
            let next = a.fresh();
            slot_test(a, first.1, &next);
            slot_test(a, second.1, &next);
            overlap(a, p, first, second, &next)?;
            for (x, y) in [(first, second), (second, first)] {
                slot_test(a, x.1, &next);
                slot_test(a, y.1, &next);
                let handlers = s.hits.iter().filter(|h| h.kind == x.0 && h.target == y.0);
                for (n, h) in handlers.enumerate() {
                    // Nothing enters a slot killed this tick (04 §3): a
                    // handler that kills its owner ends the owner's side,
                    // and the pair with it, as the interpreter's
                    // `enterable` tests each entry.
                    if n > 0 {
                        slot_test(a, x.1, &next);
                    }
                    let skip = a.fresh();
                    let trail = &p.kinds[h.kind].trails[h.trail];
                    a.op(format!("ld de, {}", hex(x.1)));
                    if s.suspends {
                        crate::walk::bits_test(a, p, &h.freeze, &format!("jp nz, {skip}"));
                    }
                    if trail.shape != Shape::D {
                        crate::code::a1(a, crate::code::resume_at(trail).unwrap_or(0));
                        a.op("ld a, [hl]");
                        a.op("and a");
                        a.op(format!("jp nz, {skip}"));
                    }
                    a.op(format!("ld a, LOW({})", hex(y.1)));
                    a.op("ldh [hOther], a");
                    a.op(format!("ld a, HIGH({})", hex(y.1)));
                    a.op("ldh [hOther + 1], a");
                    let script = &p.scripts[trail.script];
                    a.op(format!("call {}", crate::label(trail.script, script.entry)));
                    a.label(skip);
                }
            }
            a.label(next);
        }
    }
    a.op("ret");
    Ok(())
}

pub(crate) fn slot_test(a: &mut Asm, slot: u16, skip: &str) {
    a.op(format!("ld a, [{}]", hex(slot)));
    a.op("dec a");
    a.op("cp $3F");
    a.op(format!("jp nc, {skip}"));
}

/// The strict AABB test of two slots' boxes, each at its offset from its
/// position's floor (the whole-pixel bytes of `pos`), jumping to `apart`
/// unless they overlap: per axis, with d the second box's start less the
/// first's, they overlap when −w2 < d < w1, which is
/// d + w2 − 1 < w1 + w2 − 1 unsigned.
fn overlap(
    a: &mut Asm,
    p: &Program,
    first: (usize, u16, usize),
    second: (usize, u16, usize),
    apart: &str,
) -> Result<(), EmitError> {
    let pos = |k: usize, axis: &str| {
        p.kinds[k]
            .fields
            .iter()
            .find(|f| f.name == format!("pos.{axis}"))
            .map(|f| f.offset + 1)
            .ok_or_else(|| EmitError::Lir(format!("{} has no pos.{axis}", p.kinds[k].name)))
    };
    let (h1, h2) = (p.kinds[first.0].hitbox, p.kinds[second.0].hitbox);
    for (axis, o1, o2, w1, w2) in [("x", h1.x, h2.x, h1.w, h2.w), ("y", h1.y, h2.y, h1.h, h2.h)] {
        let limit = i32::from(w1) + i32::from(w2) - 1;
        if limit <= 0 {
            a.op(format!("jp {apart}"));
            return Ok(());
        }
        let c = i32::from(o2) - i32::from(o1) + i32::from(w2) - 1;
        let (at1, at2) = (
            first.1 + pos(first.0, axis)?,
            second.1 + pos(second.0, axis)?,
        );
        a.op(format!("ld a, [{}]", hex(at1)));
        a.op("cpl");
        a.op("ld c, a");
        a.op(format!("ld a, [{}]", hex(at1 + 1)));
        a.op("cpl");
        a.op("ld b, a");
        a.op("inc bc");
        a.op(format!("ld a, [{}]", hex(at2)));
        a.op("ld l, a");
        a.op(format!("ld a, [{}]", hex(at2 + 1)));
        a.op("ld h, a");
        a.op("add hl, bc");
        a.op(format!("ld bc, {}", hex(c as u16)));
        a.op("add hl, bc");
        a.op("ld a, l");
        a.op(format!("sub LOW({limit})"));
        a.op("ld a, h");
        a.op(format!("sbc HIGH({limit})"));
        a.op(format!("jp nc, {apart}"));
    }
    Ok(())
}

/// The source a script's section is named for: its entry block's.
pub fn origin(s: &Script) -> (String, u32) {
    s.blocks
        .get(s.entry)
        .map_or((String::new(), 1), |b| (b.file.clone(), b.line))
}
