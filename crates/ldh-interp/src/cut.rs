//! `cut [fade N] { body }` (04 §7 ▸ `cut`, pacing and tick count; 04 ▸ 5;
//! question 519). Reached in tick T at its trail's turn, the cut issues a
//! suspension of every other owner, as `suspend others` does, or waits to
//! issue behind one in force (the first in walk order wins, rulings ▸
//! Fifteenth round 3). The armed tick, T for a bare cut and T + N with a
//! fade, publishes with the display off, so its drain is a flush; the
//! body runs between it and the next tick as its trail's proc body, its
//! writes landing at once; and the suspension lifts at the start of
//! phase 3 of the tick the trail resumes in, T + 1 or T + 2N, as a
//! `suspend others { wait 1 }` issued in tick T lifts at its issuer's turn
//! there, so phase 2 of that tick is still frozen (review rv97 F2).
//!
//! A `goto` in the body starts the new scene between those ticks: the old
//! scene's trails are aborted there, the new scene's first tick runs with
//! the display off, and its next N ticks are fade-in ticks in which every
//! owner is suspended (04 §7 ▸ A `goto` in a cut body). A cut issued in
//! that first tick stands still through the freeze, as its trail's wait
//! does: its fade-out, its armed tick and its resume come the freeze's
//! length later (rulings ▸ Hundred-third round 2).
//!
//! The fade's palette steps are not in the record (06 ▸ Trace format),
//! but the screen takes them: `world.screen.shift` follows the ROM's
//! `FadeStep` (05 ▸ Fades and flicker, Revision 596), ⌊3i ÷ N⌋ after the
//! i-th tick out and 3 − ⌊3i ÷ N⌋ after the i-th tick in, so `shown` reads
//! a faded-blank screen as the ROM's BGP does. A cut in an awaited task
//! is its trail's (04 ▸ 4): its body runs with the task's locals swapped
//! in (question 519 (d), leaf jfh0SY). A cut in a `race` branch stops the
//! run as Unsupported when its body would run, since the branch's locals
//! are not the trail's between ticks. A body that waits stops the run
//! too, as a checker defect: a body is its trail's proc body, which never
//! waits (04 ▸ 7), so D-CUT-BODY-WAITS refuses it and only a forced
//! verdict gets here (review rv221 F1); the ROM keeps its Errata 84
//! reading, resuming the rest of the body at the trail's next turn, as
//! defense in depth.

use ldh_ir::ast::{Stmt, StmtKind, Suspended};

use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow, Outcome, Running};
use crate::memory::{OwnerId, TrailSlot, World};
use crate::model::Model;
use crate::trail::{Env, Frame, TrailLabel, Wait};

/// What a cut freezes: every owner but its own trail (04 ▸ 5).
static OTHERS: Suspended = Suspended::Others;

const IN_BRANCH: &str = "a `cut` in a `race` branch";
const SEAMLESS: &str = "a `seamless` `goto` in a cut's body";

/// What [`Unsupported`](crate::error::Unsupported) names for a cut body
/// that waits: a body is its trail's proc body (04 §7), which never
/// waits, so D-CUT-BODY-WAITS refuses it and only an unchecked tree
/// reaches the stop.
pub(crate) const BODY_WAITS: &str =
    "a cut body that waits, which D-CUT-BODY-WAITS refuses (a checker defect)";

/// A cut that has issued: whose, the statement, the tick it issued, and
/// the ticks its clock has stood still.
#[derive(Clone, Copy, Debug)]
pub struct Cutting<'a> {
    issuer: (OwnerId, TrailLabel),
    stmt: &'a Stmt,
    reached: u32,
    /// Ticks up to the armed one in which the cutting trail was frozen:
    /// the fade-in a cut's `goto` handed the scene, for a cut issued in its
    /// first tick (rulings ▸ Hundred-third round 2). Its fade-out and its
    /// waits begin once the freeze ends, as its trail's wait does.
    paused: u32,
    ran: bool,
}

impl<'a> Cutting<'a> {
    fn fade(&self) -> u32 {
        match self.stmt.kind {
            StmtKind::Cut { fade, .. } => u32::from(fade.unwrap_or(0)),
            _ => 0,
        }
    }

    fn body(&self) -> &'a [Stmt] {
        match &self.stmt.kind {
            StmtKind::Cut { body, .. } => body,
            _ => &[],
        }
    }

    /// The tick whose frame is flushed before the body.
    fn armed(&self) -> u32 {
        self.reached + self.paused + self.fade()
    }

    /// The tick the cutting trail resumes in: T + 1, or T + 2N, later by
    /// the ticks its clock stood still.
    fn resumes(&self) -> u32 {
        self.reached + self.paused + (2 * self.fade()).max(1)
    }
}

impl<'a> Exec<'_, 'a> {
    /// The cut on top of `frames`, reached or waiting: it issues and its
    /// trail waits for its resume tick, or it waits for the suspension in
    /// force to end.
    pub(crate) fn try_cut(&mut self, frames: &mut Vec<Frame<'a>>) -> R<Flow<'a>> {
        let Some(&Frame::Cut { stmt }) = frames.last() else {
            unreachable!("the top frame is a cut")
        };
        let at = self.text(&stmt.origin);
        // A callable's body never waits (04 ▸ 4), so the checker refuses a
        // cut there; a phase-5 `finally` is none of the trail's.
        let Some(label) = self.label.filter(|_| self.running == Running::Trail) else {
            return Err(Unsupported::new("a `cut` outside a trail's own statements", at).into());
        };
        if !self.world.issue((self.owner, label), &OTHERS) {
            return Ok(Flow::Wait(Wait::Issue));
        }
        frames.pop();
        let now = self.world.ticks;
        let cut = Cutting {
            issuer: (self.owner, label),
            stmt,
            reached: now,
            paused: 0,
            ran: false,
        };
        if cut.armed() == now {
            flush(self.world, now);
        }
        self.world.cut = Some(cut);
        Ok(Flow::Wait(Wait::Tick {
            until: cut.resumes(),
            since: now,
        }))
    }
}

/// Whether the tick about to run is a faded cut's armed tick: its drain is
/// the flush, but it starts with the display on.
pub(crate) fn arms_in_this_tick(world: &World<'_>) -> bool {
    world
        .cut
        .is_some_and(|c| !c.ran && world.ticks == c.armed())
}

/// Makes tick `t`'s drain the display-off flush.
fn flush(world: &mut World<'_>, t: u32) {
    world.flush_through = Some(world.flush_through.map_or(t, |f| f.max(t)));
}

/// Between ticks, before the tick `world.ticks` begins: a cut whose trail
/// is frozen in this tick, up to its armed tick, stands still for it; a
/// faded cut's armed tick is to be flushed; the body runs after the armed
/// tick.
pub fn between<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let ran = between_cut(model, world);
    shade(world);
    ran
}

fn between_cut<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let Some(mut cut) = world.cut else {
        return Ok(());
    };
    let now = world.ticks;
    let (owner, label) = cut.issuer;
    if !cut.ran && now > cut.reached && now <= cut.armed() && world.frozen(owner, label) {
        cut.paused += 1;
        world.cut = Some(cut);
    }
    if !cut.ran && now == cut.armed() {
        flush(world, now);
    }
    if !cut.ran && now == cut.armed() + 1 {
        world.in_cut_body = true;
        let ran = run_body(model, world, cut);
        world.in_cut_body = false;
        ran?;
    }
    Ok(())
}

/// A cut's fade in the tick about to run, `world.ticks`: the screen's
/// shift, as the ROM's `FadeStep` sets the palette at the tick's start.
/// The fade out is the tick `i` after the statement's (the cut's own
/// clock, so a freeze it stood still in delays it); the fade in is the
/// tick `i` after the armed one, or after the new scene's first tick when
/// the body went to a new scene, which the fade's blank has begun.
fn shade(world: &mut World<'_>) {
    let now = world.ticks;
    if let Some(cut) = world.cut
        && !cut.ran
        && cut.fade() > 0
        && now > cut.armed() - cut.fade()
        && now <= cut.armed()
    {
        let (i, n) = (now - (cut.armed() - cut.fade()), cut.fade());
        world.screen.shift = (3 * i / n).min(3) as u8;
    }
    if let Some((armed, n)) = world.shade_in {
        let i = now.saturating_sub(armed);
        world.screen.shift = 3 - (3 * i / n).min(3) as u8;
        if i >= n {
            world.shade_in = None;
        }
    }
}

/// At the start of phase 3: the suspension of a cut whose body has run
/// lifts in the tick its trail resumes in (04 §7 ▸ `cut`, pacing and tick
/// count).
pub fn lift(world: &mut World<'_>) {
    if let Some(cut) = world.cut
        && cut.ran
        && world.ticks >= cut.resumes()
    {
        world.release(cut.issuer, &OTHERS);
        world.cut = None;
    }
}

/// Runs `body` where the cut waits: in the trail's own frames, or in the
/// awaited tasks it waits inside, each task's parameters and locals
/// swapped into `env` above its frame's start, which its names are found
/// from (task.rs), and swapped back out after. None, running nothing, for
/// a cut in a `race` branch, whose locals are its own.
fn in_tasks<'a, T>(
    frames: &mut [Frame<'a>],
    env: &mut Env,
    base: usize,
    body: &mut dyn FnMut(&mut Env, usize) -> T,
) -> Option<T> {
    match frames.last_mut() {
        Some(Frame::Race {
            branches,
            prefix,
            task: Some(_),
            ..
        }) => {
            let [b] = branches.as_mut_slice() else {
                unreachable!("a task's frame holds one branch")
            };
            env.slots.append(&mut b.locals);
            let out = in_tasks(&mut b.frames, env, *prefix, body);
            b.locals = env.slots.split_off(*prefix);
            out
        }
        Some(Frame::Race { .. }) => None,
        _ => Some(body(env, base)),
    }
}

/// The body, with the trail's locals (and an awaited task's), after the armed tick's queued
/// writes have landed; its own writes land at once. A `goto` it makes
/// starts the new scene now.
fn run_body<'a>(model: &Model<'a>, world: &mut World<'a>, cut: Cutting<'a>) -> R<()> {
    world.queue.flush(&mut world.screen);
    let (owner, label) = cut.issuer;
    let taken = world
        .owner_mut(owner)
        .map(|o| std::mem::replace(o.trail(label), TrailSlot::Running));
    let Some(TrailSlot::Active(mut trail)) = taken else {
        // Its trail has ended: nothing runs, and its suspension goes.
        if let (Some(slot), Some(o)) = (taken, world.owner_mut(owner)) {
            *o.trail(label) = slot;
        }
        world.release(cut.issuer, &OTHERS);
        world.cut = None;
        return Ok(());
    };
    let generation = crate::replaced::incarnation(world, owner);
    let at = crate::model::origin_text(model.program, &cut.stmt.origin);
    let ran = in_tasks(&mut trail.frames, &mut trail.env, 0, &mut |env, base| {
        let mut frames = vec![Frame::block(cut.body(), env.slots.len())];
        let mut exec = Exec {
            model,
            world: &mut *world,
            owner,
            label: Some(label),
            running: Running::Body,
            tear: crate::trail::Opted::default(),
        };
        exec.run(&mut frames, env, base).and_then(|out| match out {
            // The body's run ended by waiting: a cut body never waits
            // (04 §7), so the checker refused it (D-CUT-BODY-WAITS), and
            // only a forced verdict gets here. Before the stop, the
            // outcome was mapped to `()` and the rest of the body was
            // silently dropped, where the ROM ran it at the trail's next
            // turn (patterns.md Errata 84).
            Outcome::Waiting(_) => Err(Unsupported::new(BODY_WAITS, at).into()),
            _ => Ok(()),
        })
    });
    let in_branch = ran.is_none();
    let mut out = ran.unwrap_or(Ok(()));
    if crate::replaced::swap_in(world, owner, generation) {
        // The body's spawn replaced its own owner (replaced.rs): the trail
        // dies here, its `finally` bodies with the old fields.
        let mut exec = Exec {
            model,
            world: &mut *world,
            owner,
            label: Some(label),
            running: Running::Trail,
            tear: crate::trail::Opted::default(),
        };
        let aborted = exec.abort(&mut trail.frames, &mut trail.env, 0);
        crate::replaced::put_back(world, owner, label, generation, TrailSlot::Idle);
        out = out.and(aborted.map(|_| ()));
    } else if let Some(o) = world.owner_mut(owner) {
        *o.trail(label) = TrailSlot::Active(trail);
    }
    if in_branch {
        return Err(Unsupported::new(IN_BRANCH, at).into());
    }
    out?;
    // A camera move in the body has every line the ring gains written with
    // its own writes, at once (stream_lines.rs).
    crate::stream_lines::catch_up(model, world, true);
    // Every dirty canvas tile, copied with the display off (canvas.rs).
    crate::canvas::cut_end(model, world);
    world.queue.flush(&mut world.screen);
    if let Some(c) = &mut world.cut {
        c.ran = true;
    }
    if cut.fade() > 0 {
        world.shade_in = Some((cut.armed(), cut.fade()));
    }
    if world.change.is_some() {
        return Err(Unsupported::new(SEAMLESS, at).into());
    }
    let Some((scene, seamless)) = world.goto.take() else {
        return Ok(());
    };
    if seamless {
        return Err(Unsupported::new(SEAMLESS, at).into());
    }
    let now = world.ticks;
    crate::lifecycle::goto_now(model, world, scene, false)?;
    // The new scene's first tick is blank, and the fade in steps from the
    // next (cut.asm ▸ CutBetween, CutTick).
    if let Some((from, _)) = &mut world.shade_in {
        *from += 1;
    }
    // The new scene's first tick runs with the display off, and no more:
    // the armed tick, the `goto`'s, has been flushed already.
    world.flush_through = Some(now);
    world.cut = None;
    let n = cut.fade();
    if n > 0 {
        world.fade_in = Some((now + 1, now + 1 + n));
    }
    Ok(())
}
