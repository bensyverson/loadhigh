//! A cut's `every N` timers (patterns.md Errata 83 and 85). ldh-interp
//! counts `every N` down in phase 2, before the walk, wherever its trail is
//! not frozen then (scheduler.rs ▸ logic); the ROM counts a T record's
//! timer at its turn (CW_T). Two places in a cut's timeline fall between
//! the two. In the tick T it is issued, the trails walked after the cutter
//! counted in phase 2 but are frozen at their turn: `CutCount_<site>`,
//! called at the issue, counts them there. In the tick its trail resumes,
//! the suspension lifts at the start of phase 3, after phase 2 left every
//! frozen timer alone: `CutLift_<site>` gives each one more tick, which
//! its turn takes back. A timer at 0 is due, and stays so. Neither applies
//! while another suspension is in force, which froze the same trails in
//! phase 2 too, nor the lift in a tick the walk does not run (a fade-in
//! tick, cut.asm ▸ CutTick).

use ldh_ir::lir::{KindStep, Program, Scene, Shape, SiteIx, Trail, Trigger, WalkStep};

use crate::asm::{Asm, hex};

/// Whether trail `t` is an `every N` record the site freezes, its timer
/// the trigger's: one whose body waits counts its phase in its track
/// block (ldh-lower trail_code.rs ▸ every_phase), and the lowering refuses
/// it beside a `cut`.
fn frozen(t: &Trail, site: SiteIx) -> bool {
    matches!(t.trigger, Trigger::Every(_))
        && t.shape == Shape::T
        && t.track.is_none()
        && t.frozen_by.contains(&site)
}

/// What a scene's walk visits, in order: a scene trail, or a slot of a
/// kind.
#[derive(Clone, Copy)]
enum Unit {
    Scene(usize),
    Slot { slot: u16, kind: usize },
}

fn units(p: &Program, s: &Scene) -> Vec<Unit> {
    let mut out = Vec::new();
    for step in &s.walk {
        match step {
            WalkStep::SceneTrail(i) => out.push(Unit::Scene(*i)),
            WalkStep::Slots(g) => {
                let group = &p.groups[*g];
                out.extend(group.slots.iter().map(|&slot| Unit::Slot {
                    slot,
                    kind: group.kind,
                }));
            }
            WalkStep::FreezeTest { .. } => {}
        }
    }
    out
}

/// The trail holding the site: the scene's trail `i`, or kind `k`'s.
#[derive(Clone, Copy)]
enum Cutter {
    Scene(usize),
    Kind { kind: usize, trail: usize },
}

fn cutter(p: &Program, s: &Scene, site: SiteIx) -> Option<Cutter> {
    if let Some(i) = s.trails.iter().position(|t| t.sites.contains(&site)) {
        return Some(Cutter::Scene(i));
    }
    p.kinds.iter().enumerate().find_map(|(kind, k)| {
        let trail = k.trails.iter().position(|t| t.sites.contains(&site))?;
        Some(Cutter::Kind { kind, trail })
    })
}

/// The frozen records of kind `k`'s trails walked after its trail `after`
/// (every one, with None), as offsets in the slot.
fn kind_records(p: &Program, k: usize, after: Option<usize>, site: SiteIx) -> Vec<u16> {
    let kind = &p.kinds[k];
    let mut past = after.is_none();
    let mut out = Vec::new();
    for step in &kind.walk {
        let KindStep::Trail(i) = step else {
            continue;
        };
        if past && frozen(&kind.trails[*i], site) {
            out.extend(kind.trails[*i].record);
        }
        if Some(*i) == after {
            past = true;
        }
    }
    out
}

/// A unit's frozen records as absolute addresses, behind a live test for
/// a slot.
fn count_unit(a: &mut Asm, p: &Program, s: &Scene, u: Unit, site: SiteIx) {
    match u {
        Unit::Scene(i) => {
            if frozen(&s.trails[i], site)
                && let Some(r) = s.trails[i].record
            {
                less(a, s.record + r);
            }
        }
        Unit::Slot { slot, kind } => {
            let records = kind_records(p, kind, None, site);
            if records.is_empty() {
                return;
            }
            let dead = a.fresh();
            a.op(format!("ld a, [{}]", hex(slot)));
            a.op("dec a");
            a.op("cp $3F");
            a.op(format!("jp nc, {dead}"));
            for r in records {
                less(a, slot + r);
            }
            a.label(dead);
        }
    }
}

/// Whether the cut at `site` has a timer to count at its issue.
pub(crate) fn counts_any(p: &Program, site: SiteIx) -> bool {
    p.scenes.iter().any(|s| {
        s.trails.iter().any(|t| frozen(t, site))
            || s.groups.iter().any(|&g| {
                let kind = p.groups[g].kind;
                p.kinds[kind].trails.iter().any(|t| frozen(t, site))
            })
    })
}

/// The tests of `wSuspend`'s bytes: Z when no bit is set. A dies.
fn no_bits(a: &mut Asm, p: &Program) {
    let bytes = p.memory.symbol("wSuspend").map_or(1, |x| x.bytes);
    a.op("ld a, [wSuspend]");
    for i in 1..bytes {
        a.op("ld l, a");
        a.op(format!("ld a, [wSuspend + {i}]"));
        a.op("or l");
    }
    a.op("and a");
}

/// `CutCount_<site>`, called at the cut's issue before its bit is set,
/// `DE` the cutter's base: each frozen `every N` timer of the current scene
/// walked after the cutting trail in this tick's walk counts one tick,
/// unless another suspension is in force. A and HL die.
pub(crate) fn count(a: &mut Asm, p: &Program, site: SiteIx) {
    a.label(format!("CutCount_{site}"));
    no_bits(a, p);
    a.op("ret nz");
    for (si, s) in p.scenes.iter().enumerate() {
        let Some(c) = cutter(p, s, site) else {
            continue;
        };
        let units = units(p, s);
        if let Cutter::Kind { kind, .. } = c
            && !units
                .iter()
                .any(|u| matches!(u, Unit::Slot { kind: k, .. } if *k == kind))
        {
            continue;
        }
        let done = a.fresh();
        a.op("ld a, [wScene]");
        a.op(format!("cp {si}"));
        a.op(format!("jp nz, {done}"));
        match c {
            Cutter::Scene(i) => {
                let at = units
                    .iter()
                    .position(|u| matches!(u, Unit::Scene(j) if *j == i));
                for &u in units.iter().skip(at.map_or(units.len(), |x| x + 1)) {
                    count_unit(a, p, s, u, site);
                }
            }
            Cutter::Kind { kind, trail } => {
                // The cutter's slot is `DE`: the slots before it in the walk
                // have counted at their turn, those after it have not.
                let labels: Vec<String> = units.iter().map(|_| a.fresh()).collect();
                let mine: Vec<(usize, u16)> = (units.iter().enumerate())
                    .filter_map(|(n, u)| match *u {
                        Unit::Slot { slot, kind: k } if k == kind => Some((n, slot)),
                        _ => None,
                    })
                    .collect();
                let partials: Vec<String> = mine.iter().map(|_| a.fresh()).collect();
                for (&(_, slot), at) in mine.iter().zip(&partials) {
                    let other = a.fresh();
                    a.op("ld a, e");
                    a.op(format!("cp LOW({})", hex(slot)));
                    a.op(format!("jr nz, {other}"));
                    a.op("ld a, d");
                    a.op(format!("cp HIGH({})", hex(slot)));
                    a.op(format!("jp z, {at}"));
                    a.label(other);
                }
                a.op(format!("jp {done}"));
                for (&(n, slot), at) in mine.iter().zip(&partials) {
                    a.label(at);
                    for r in kind_records(p, kind, Some(trail), site) {
                        less(a, slot + r);
                    }
                    a.op(format!("jp {}", labels.get(n + 1).unwrap_or(&done)));
                }
                if let Some(&(first, _)) = mine.first() {
                    for (n, &u) in units.iter().enumerate().skip(first) {
                        a.label(&labels[n]);
                        count_unit(a, p, s, u, site);
                    }
                }
            }
        }
        a.label(done);
    }
    a.op("ret");
}

/// `CutLift_<site>`, which cut.asm ▸ CutTick jumps to at the start of
/// phase 3 of the tick the cutting trail resumes in, carry clear, or in a
/// fade-in tick, carry set: the site's bit cleared, then, unless carry is
/// set or another suspension is in force, each frozen `every N` timer of
/// the current scene that is not at 0 takes 1 more, which its turn in this
/// tick's walk takes back. Returns carry as it came. A and HL die.
pub(crate) fn lift(a: &mut Asm, p: &Program, site: SiteIx) {
    a.label(format!("CutLift_{site}"));
    for (byte, mask) in crate::walk::site_bytes(p, &[site]) {
        a.op(format!("ld hl, wSuspend + {byte}"));
        a.op(format!("res {}, [hl]", mask.trailing_zeros()));
    }
    a.op("ret c"); // a fade-in tick: no walk runs
    let end = a.fresh();
    no_bits(a, p);
    a.op(format!("jp nz, {end}"));
    for (si, scene) in p.scenes.iter().enumerate() {
        let records: Vec<u16> = scene
            .trails
            .iter()
            .filter(|t| frozen(t, site))
            .filter_map(|t| t.record.map(|r| scene.record + r))
            .collect();
        let mut slotted: Vec<(u16, u16)> = Vec::new();
        for &g in &scene.groups {
            let group = &p.groups[g];
            for r in kind_records(p, group.kind, None, site) {
                slotted.extend(group.slots.iter().map(|&slot| (slot, r)));
            }
        }
        if records.is_empty() && slotted.is_empty() {
            continue;
        }
        let other = a.fresh();
        a.op("ld a, [wScene]");
        a.op(format!("cp {si}"));
        a.op(format!("jp nz, {other}"));
        for r in records {
            more(a, r);
        }
        for (slot, r) in slotted {
            let dead = a.fresh();
            a.op(format!("ld a, [{}]", hex(slot)));
            a.op("dec a");
            a.op("cp $3F");
            a.op(format!("jr nc, {dead}"));
            more(a, slot + r);
            a.label(dead);
        }
        a.label(other);
    }
    a.label(end);
    a.op("and a"); // carry clear: CutTick's caller runs the tick
    a.op("ret");
}

/// The 16-bit timer at `at` takes 1 more unless it is 0.
fn more(a: &mut Asm, at: u16) {
    let done = a.fresh();
    a.op(format!("ld hl, {}", hex(at)));
    a.op("ld a, [hl+]");
    a.op("or [hl]");
    a.op(format!("jr z, {done}"));
    a.op("dec l");
    a.op("inc [hl]");
    a.op(format!("jr nz, {done}"));
    a.op("inc l");
    a.op("inc [hl]");
    a.label(done);
}

/// The 16-bit timer at `at` counts one tick unless it is 0, as CW_T
/// counts it, so at 0 it is due at its next turn.
fn less(a: &mut Asm, at: u16) {
    let done = a.fresh();
    a.op(format!("ld hl, {}", hex(at)));
    a.op("ld a, [hl+]");
    a.op("or [hl]");
    a.op(format!("jr z, {done}"));
    a.op("dec l");
    a.op("ld a, [hl]");
    a.op("sub 1");
    a.op("ld [hl+], a");
    a.op(format!("jr nc, {done}"));
    a.op("dec [hl]");
    a.label(done);
}
