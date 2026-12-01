//! Phase 3, the compiled walk (patterns.md §9): each scene's first and
//! second walks, and each kind's walk and second walk, from LIR's walk
//! steps; CW_D, CW_R, CW_T, CW_SLOT, CW_KILL, CW_SUSP and its guards, the
//! owner test, the raise take-back on every skip path, and the return to
//! a `race`'s parent trail after a later branch won (Errata 35).

use ldh_ir::lir::{Idle, KindStep, Program, Scene, Shape, SiteIx, Trail, Trigger, WalkStep};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{a1, button_mask};
use crate::walk_track;

/// `wSuspend`'s bits for `sites`, by byte: `(byte, mask)`.
pub fn site_bytes(p: &Program, sites: &[SiteIx]) -> Vec<(u8, u8)> {
    let mut out: Vec<(u8, u8)> = Vec::new();
    for &s in sites {
        let bit = p.suspend_sites[s].bit;
        match out.iter_mut().find(|(b, _)| *b == bit / 8) {
            Some((_, m)) => *m |= 1 << (bit % 8),
            None => out.push((bit / 8, 1 << (bit % 8))),
        }
    }
    out
}

/// A test of `sites`' bits that jumps (`jp nz`) or returns (`ret nz`).
pub fn bits_test(a: &mut Asm, p: &Program, sites: &[SiteIx], then: &str) {
    for (byte, mask) in site_bytes(p, sites) {
        a.op(format!("ld a, [wSuspend + {byte}]"));
        a.op(format!("and {mask}"));
        a.op(then);
    }
}

fn entry_label(p: &Program, t: &Trail) -> String {
    crate::label(t.script, p.scripts[t.script].entry)
}

/// Where the walk's steps are labeled for a `race`'s return to its
/// parent's turn: `prefix` followed by the trail's index.
#[derive(Clone, Copy)]
struct Rejoins<'s> {
    trails: &'s [Trail],
    prefix: &'s str,
}

impl Rejoins<'_> {
    /// The label of trail `j`'s step.
    fn label(&self, j: usize) -> String {
        format!("{}{j}", self.prefix)
    }

    /// Labels trail `j`'s step when a branch's win returns to it.
    fn mark(&self, a: &mut Asm, j: usize) {
        if self.trails.iter().any(|t| t.rejoin == Some(j)) {
            a.label(self.label(j));
        }
    }

    /// The label a win of trail `t`'s branch returns to.
    fn target(&self, t: &Trail) -> Option<String> {
        t.rejoin.map(|j| self.label(j))
    }
}

/// After a `race` branch's turn: when it won (`hRejoin`, set by
/// races.rs ▸ rejoin), clear the flag and go back to the parent's step,
/// whose turn runs the join; else on to `next`.
fn rejoin_test(a: &mut Asm, to: Option<&str>, next: &str) {
    if let Some(to) = to {
        a.op("ldh a, [hRejoin]");
        a.op("and a");
        a.op(format!("jr z, {next}"));
        a.op("xor a");
        a.op("ldh [hRejoin], a");
        a.op(format!("jp {to}"));
    }
}

/// One trail's turn: CW_D (by its trigger), CW_R or CW_T; for a `race`
/// branch, the return to its parent's step `rejoin` when it won. A
/// tracked handler with branches of its own is `late`: its track block is
/// called after their steps (walk_track.rs).
fn shape(
    a: &mut Asm,
    p: &Program,
    t: &Trail,
    rejoin: Option<&str>,
    late: bool,
) -> Result<(), EmitError> {
    if !late
        && let (Some(track), Idle::Block(idle), Some(at)) =
            (t.track, t.idle, crate::code::resume_at(t))
    {
        // A `when` handler (patterns.md Errata 181): idle, its entry tests
        // and keeps the edge; busy, the resume runs and then the track
        // block keeps the condition's value, unless the turn killed the
        // slot (ldh-interp scheduler.rs ▸ the waiting handler's edge).
        let (busy, done) = (a.fresh(), a.fresh());
        let idle = crate::label(t.script, idle);
        crate::code::a1(a, at);
        a.op("ld a, [hl+]");
        a.op(format!("cp HIGH({idle})"));
        a.op(format!("jr nz, {busy}"));
        a.op("ld a, [hl]");
        a.op(format!("cp LOW({idle})"));
        a.op(format!("jr nz, {busy}"));
        shape_of(a, p, t, rejoin)?;
        a.op(format!("jp {done}"));
        a.label(busy);
        shape_of(a, p, t, rejoin)?;
        a.op("ld a, [de]");
        a.op("bit 6, a");
        a.op(format!("jr nz, {done}"));
        a.op(format!("call {}", crate::label(t.script, track)));
        a.label(done);
        return Ok(());
    }
    shape_of(a, p, t, rejoin)
}

fn shape_of(a: &mut Asm, p: &Program, t: &Trail, rejoin: Option<&str>) -> Result<(), EmitError> {
    if rejoin.is_some() && t.shape == Shape::D {
        return Err(EmitError::Lir(format!(
            "{}: a race branch with no record",
            t.name
        )));
    }
    let k = t.record.unwrap_or(0);
    match t.shape {
        Shape::D => match t.trigger {
            Trigger::EveryFrame => a.op(format!("call {}", entry_label(p, t))),
            Trigger::Press(b) | Trigger::Release(b) => {
                let latch = if matches!(t.trigger, Trigger::Press(_)) {
                    "hPressed"
                } else {
                    "hReleased"
                };
                a.op(format!("ldh a, [{latch}]"));
                a.op(format!("and {}", button_mask(b)));
                a.op(format!("call nz, {}", entry_label(p, t)));
            }
            Trigger::Event(_) | Trigger::Hit(_) => {}
            ref other => {
                return Err(EmitError::NoRow(format!(
                    "a D trail triggered by {other:?}"
                )));
            }
        },
        Shape::R => {
            let n = a.fresh();
            a1(a, k);
            a.op("ld a, [hl+]");
            a.op("and a");
            a.op(format!("jr z, {n}"));
            a.op("ld l, [hl]");
            a.op("ld h, a");
            a.op("rst RST_JPHL");
            rejoin_test(a, rejoin, &n);
            a.label(n);
        }
        Shape::T => {
            let (n, rdy, nb) = (a.fresh(), a.fresh(), a.fresh());
            a1(a, k);
            a.op("ld a, [hl+]");
            a.op("or [hl]");
            a.op(format!("jr z, {rdy}"));
            a.op("dec l");
            a.op("ld a, [hl]");
            a.op("sub 1");
            a.op("ld [hl+], a");
            a.op(format!("jr nc, {nb}"));
            a.op("dec [hl]");
            a.op(format!("jr {n}"));
            a.label(&nb);
            a.op("or [hl]");
            a.op(format!("jr nz, {n}"));
            a.label(rdy);
            a.op("inc l");
            a.op("ld a, [hl+]");
            a.op("and a");
            a.op(format!("jr z, {n}"));
            a.op("ld l, [hl]");
            a.op("ld h, a");
            a.op("rst RST_JPHL");
            rejoin_test(a, rejoin, &n);
            a.label(n);
        }
    }
    Ok(())
}

/// RAISE_TAKE_TEST and RAISE_TAKE for the record at `k` from `DE`.
pub fn raise_take(a: &mut Asm, k: u16) {
    let done = a.fresh();
    a.op("ld a, [wRaisedH + 1]");
    a.op("inc a");
    a.op(format!("jr z, {done}"));
    a1(a, k - 1);
    a.op("ld a, [hl+]");
    a.op("and a");
    a.op(format!("jr z, {done}"));
    a.op("ld a, [hl]");
    a.op("sub 1");
    a.op("ld [hl+], a");
    a.op(format!("jr nc, {done}"));
    a.op("dec [hl]");
    a.label(done);
}

/// The CW_SUSP guard on the bits that freeze a trail, then the CW_SUSP
/// owner test: to `skip` when its turn is frozen.
pub(crate) fn frozen_test(a: &mut Asm, p: &Program, t: &Trail, skip: &str) {
    bits_test(a, p, &t.frozen_by, &format!("jp nz, {skip}"));
    if !t.owner_test.is_empty() {
        // The owner test applies while any of the trail's own sites is
        // active: with none set, every slot runs its script.
        let (run, test) = (a.fresh(), a.fresh());
        for (byte, mask) in site_bytes(p, &t.owner_test) {
            a.op(format!("ld a, [wSuspend + {byte}]"));
            a.op(format!("and {mask}"));
            a.op(format!("jr nz, {test}"));
        }
        a.op(format!("jr {run}"));
        a.label(test);
        a.op("ld hl, wSuspOwner");
        a.op("ld a, [hl+]");
        a.op("cp e");
        a.op(format!("jp nz, {skip}"));
        a.op("ld a, [hl]");
        a.op("cp d");
        a.op(format!("jp nz, {skip}"));
        a.label(run);
    }
}

/// A trail's turn in a second walk: its shape under [`frozen_test`]; the
/// skip path takes back this tick's raise of a raisable record.
fn guarded(
    a: &mut Asm,
    p: &Program,
    t: &Trail,
    rejoin: Option<&str>,
    late: bool,
) -> Result<(), EmitError> {
    let guards = !t.frozen_by.is_empty() || !t.owner_test.is_empty();
    if !guards {
        return shape(a, p, t, rejoin, late);
    }
    let (skip, after) = (a.fresh(), a.fresh());
    frozen_test(a, p, t, &skip);
    shape(a, p, t, rejoin, late)?;
    a.op(format!("jp {after}"));
    a.label(skip);
    if t.link {
        raise_take(a, t.record.unwrap_or(0));
    }
    a.label(after);
    Ok(())
}

pub fn kind_walk(a: &mut Asm, p: &Program, k: usize) -> Result<(), EmitError> {
    let kind = &p.kinds[k];
    a.label(format!("K{k}_walk"));
    let prefix = format!("K{k}_walk_t");
    let r = Rejoins {
        trails: &kind.trails,
        prefix: &prefix,
    };
    for (j, step) in kind.walk.iter().enumerate() {
        match step {
            KindStep::Trail(i) => {
                let t = &kind.trails[*i];
                let late = walk_track::is_late(&kind.trails, *i);
                if late {
                    walk_track::turn_start(a, p, t, false);
                }
                r.mark(a, *i);
                shape(a, p, t, r.target(t).as_deref(), late)?;
                walk_track::turn_end(a, &kind.trails, *i);
            }
            KindStep::KillTest => kill_test(a),
            KindStep::FreezeTest { sites, into_second } => {
                let then = if *into_second {
                    format!("jp nz, K{k}_walkS_{j}")
                } else {
                    "ret nz".to_owned()
                };
                bits_test(a, p, sites, &then);
            }
        }
    }
    a.op("ret");
    Ok(())
}

/// The kind's second walk: every trail under its guard; a freeze test's
/// place is the first walk's jump target.
pub fn kind_walk_second(a: &mut Asm, p: &Program, k: usize) -> Result<(), EmitError> {
    let kind = &p.kinds[k];
    a.label(format!("K{k}_walkS"));
    let prefix = format!("K{k}_walkS_t");
    let r = Rejoins {
        trails: &kind.trails,
        prefix: &prefix,
    };
    for (j, step) in kind.walk.iter().enumerate() {
        match step {
            KindStep::Trail(i) => {
                let t = &kind.trails[*i];
                let late = walk_track::is_late(&kind.trails, *i);
                if late {
                    walk_track::turn_start(a, p, t, true);
                }
                r.mark(a, *i);
                guarded(a, p, t, r.target(t).as_deref(), late)?;
                walk_track::turn_end(a, &kind.trails, *i);
            }
            KindStep::KillTest => kill_test(a),
            KindStep::FreezeTest { .. } => a.label(format!("K{k}_walkS_{j}")),
        }
    }
    a.op("ret");
    Ok(())
}

fn kill_test(a: &mut Asm) {
    a.op("ld a, [de]");
    a.op("bit 6, a");
    a.op("ret nz");
}

fn cw_slot(a: &mut Asm, slot: u16, walk: &str) {
    let f = a.fresh();
    a.op(format!("ld de, {}", hex(slot)));
    a.op("ld a, [de]");
    a.op("dec a");
    a.op("cp $3F");
    a.op(format!("jr nc, {f}"));
    a.op(format!("call {walk}"));
    a.label(f);
}

/// The freeze test that follows step `j`, if any.
fn freeze_after(s: &Scene, j: usize) -> Option<(&Vec<SiteIx>, bool)> {
    match s.walk.get(j + 1) {
        Some(WalkStep::FreezeTest { sites, into_second }) => Some((sites, *into_second)),
        _ => None,
    }
}

/// `P3_<s>`, and `P3S_<s>` when the scene can suspend.
pub fn scene_walks(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    let s = &p.scenes[si];
    let end = format!("P3_{si}_end");
    a.label(format!("P3_{si}"));
    if s.suspends {
        let bytes = p.memory.symbol("wSuspend").map_or(1, |x| x.bytes);
        a.op("ld a, [wSuspend]");
        for i in 1..bytes {
            a.op("ld b, a");
            a.op(format!("ld a, [wSuspend + {i}]"));
            a.op("or b");
        }
        a.op("and a");
        a.op(format!("jp nz, P3S_{si}"));
    }
    let prefix = format!("P3_{si}_t");
    let r = Rejoins {
        trails: &s.trails,
        prefix: &prefix,
    };
    for (j, step) in s.walk.iter().enumerate() {
        let test = |a: &mut Asm, point: String| {
            if let Some((sites, into)) = freeze_after(s, j) {
                let to = if into { point } else { end.clone() };
                bits_test(a, p, sites, &format!("jp nz, {to}"));
            }
        };
        match step {
            WalkStep::SceneTrail(i) => {
                let t = &s.trails[*i];
                let late = walk_track::is_late(&s.trails, *i);
                if late {
                    a.op(format!("ld de, {}", hex(s.record)));
                    walk_track::turn_start(a, p, t, false);
                }
                r.mark(a, *i);
                a.op(format!("ld de, {}", hex(s.record)));
                shape(a, p, t, r.target(t).as_deref(), late)?;
                walk_track::turn_end(a, &s.trails, *i);
                test(a, format!("P3S_{si}_{j}"));
            }
            WalkStep::Slots(g) => {
                let group = &p.groups[*g];
                for (n, &slot) in group.slots.iter().enumerate() {
                    cw_slot(a, slot, &format!("K{}_walk", group.kind));
                    test(a, format!("P3S_{si}_{j}_{n}"));
                }
            }
            WalkStep::FreezeTest { .. } => {}
        }
    }
    a.label(&end);
    a.op("ret");
    if !s.suspends {
        return Ok(());
    }
    a.label(format!("P3S_{si}"));
    let prefix = format!("P3S_{si}_t");
    let r = Rejoins {
        trails: &s.trails,
        prefix: &prefix,
    };
    for (j, step) in s.walk.iter().enumerate() {
        let point = freeze_after(s, j).is_some();
        match step {
            WalkStep::SceneTrail(i) => {
                let t = &s.trails[*i];
                let late = walk_track::is_late(&s.trails, *i);
                if late {
                    a.op(format!("ld de, {}", hex(s.record)));
                    walk_track::turn_start(a, p, t, true);
                }
                r.mark(a, *i);
                a.op(format!("ld de, {}", hex(s.record)));
                guarded(a, p, t, r.target(t).as_deref(), late)?;
                walk_track::turn_end(a, &s.trails, *i);
                if point {
                    a.label(format!("P3S_{si}_{j}"));
                }
            }
            WalkStep::Slots(g) => {
                let group = &p.groups[*g];
                for (n, &slot) in group.slots.iter().enumerate() {
                    cw_slot(a, slot, &format!("K{}_walkS", group.kind));
                    if point {
                        a.label(format!("P3S_{si}_{j}_{n}"));
                    }
                }
            }
            WalkStep::FreezeTest { .. } => {}
        }
    }
    a.op("ret");
    Ok(())
}
