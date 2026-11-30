//! The run: to the ready test, then one `run` request per tick, each
//! stopping where the counter reads one more, with the frame budget on.

use gbcli_protocol::{ErrorCode, Op, ProfileArgs, RoutineRow, RunArgs, Start, StopReason};

use super::{MeasureError, Probe, RoutineCost, Script, TickCost, TickProfile};
use crate::{HarnessError, Serve};

/// The frames one tick may take before its run gives up: a tick that lags
/// longer fails the measurement rather than being misread.
const TICK_FRAMES: u64 = 120;
/// The frames the run after a tick that armed a `cut` may take: it
/// carries the cut's between-ticks wait, which may take as long as it
/// needs (04 §7 ▸ `cut`; 06 ▸ Budgets, Revision 615), bounded only so a
/// body that never ends fails the measurement (review rv156 F1).
const CUT_FRAMES: u64 = READY_FRAMES;
/// The frames the ROM may take to reach its ready test.
const READY_FRAMES: u64 = 600;
/// T-cycles per M-cycle at the DMG's single speed.
const T_PER_M: u64 = 4;

/// What one stop read: the counter's value, the scene byte, the
/// scene-start counter, the display-off byte, which at a tick's end
/// stop still holds that tick's, and whether a cut's body is due before
/// the next tick.
struct Stop {
    counter: u64,
    scene: Option<u8>,
    starts: Option<u16>,
    tick_off: Option<bool>,
    cut_due: bool,
}

/// What one run found: its stop's reads, its active M-cycles, of them
/// the M-cycles of a cut's between-ticks wait when the run was profiled,
/// and whether it stopped on its `until`.
struct Ran {
    stop: Stop,
    m: u64,
    cut_wait: u64,
    reached: bool,
    /// The routines the run's profile found, most exclusive cycles first.
    routines: Vec<RoutineRow>,
}

fn pipe(why: String) -> MeasureError {
    MeasureError::Harness(HarnessError::Pipe(why))
}

/// Whether gbcli refused a run because its frame budget ended first: it
/// answers that with an error, not a stop.
fn out_of_frames(e: &MeasureError) -> bool {
    matches!(
        e,
        MeasureError::Harness(HarnessError::Gbcli { error, .. })
            if error.code == ErrorCode::BudgetExhausted
    )
}

fn run(serve: &mut Serve, probe: &Probe, args: RunArgs) -> Result<Ran, MeasureError> {
    let made = serve.call(Op::Run(args)).map_err(MeasureError::Harness)?;
    let reached = matches!(
        made.stop.as_ref().map(|s| &s.reason),
        Some(StopReason::Predicate { .. })
    );
    let values = made
        .reads
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            r.value
                .ok_or_else(|| pipe(format!("`{}` read no value: {:?}", r.expr, r.error)))
        })
        .collect::<Result<Vec<i64>, _>>()?;
    let want = probe.reads().len();
    if values.len() != want {
        return Err(pipe(format!(
            "a run answered {} reads of {want}",
            values.len()
        )));
    }
    let halves = probe.counter.halves();
    let counter = values[..halves]
        .iter()
        .rev()
        .fold(0u64, |acc, v| (acc << 16) | (*v as u64 & 0xFFFF));
    let scene = probe.scene.as_ref().map(|_| values[halves] as u8);
    let mut at = halves + usize::from(probe.scene.is_some());
    let starts = probe.scene_starts.map(|_| {
        at += 1;
        values[at - 1] as u16
    });
    let tick_off = probe.tick_off.map(|_| {
        at += 1;
        values[at - 1] != 0
    });
    let cut_due = probe.cut.is_some() && values[at] != 0;
    // The wait is CutBetween's inclusive cycles, its callees (the body,
    // the streamer, the landing) and any interrupt in it included; it
    // never halts, so they are all active cycles.
    let cut_wait_t = match (probe.cut, &made.profile) {
        (Some(c), Some(p)) => p
            .routines
            .iter()
            .filter(|r| r.addr == c.between)
            .map(|r| r.inclusive_t)
            .sum(),
        _ => 0,
    };
    let routines = made
        .profile
        .as_ref()
        .map(|p| p.routines.clone())
        .unwrap_or_default();
    let active_t: u64 = made
        .frame_budget
        .map_or(0, |fb| fb.frames.iter().map(|f| f.active_t).sum());
    Ok(Ran {
        stop: Stop {
            counter,
            scene,
            starts,
            tick_off,
            cut_due,
        },
        m: active_t / T_PER_M,
        cut_wait: cut_wait_t / T_PER_M,
        reached,
        routines,
    })
}

/// Runs the ROM `serve` was started on to `probe`'s ready test, then tick
/// by tick under `script`, measuring each: tick k runs from the stop where
/// the counter reads its ready value + k to the one where it reads one
/// more, with that tick's keys and pokes applied as it begins.
pub fn measure_ticks(
    serve: &mut Serve,
    probe: &Probe,
    script: &Script,
) -> Result<Vec<TickCost>, MeasureError> {
    Ok(walk(serve, probe, script, None, &[], 0)?.0)
}

/// The routines that cost the most in each of `ticks`, `top` of them a
/// tick, most exclusive cycles first: the same run again from the boot
/// handoff, under the same script, with gbcli's profile on for those
/// ticks alone (the emulator is deterministic, so each is the tick
/// [`measure_ticks`] measured). A routine is a call target, so a script's
/// own statements are one routine's; its kernels and procs called through
/// a frame are their own.
pub fn profile_ticks(
    serve: &mut Serve,
    probe: &Probe,
    script: &Script,
    ticks: &[u32],
    top: u32,
) -> Result<Vec<TickProfile>, MeasureError> {
    Ok(walk(serve, probe, script, Some(Start::Boot), ticks, top)?.1)
}

/// The `top` routines of a profile's rows by their own active cycles,
/// most first: gbcli orders them with their halted cycles counted.
fn routine_costs(rows: &[RoutineRow], top: u32) -> Vec<RoutineCost> {
    let mut out: Vec<RoutineCost> = rows
        .iter()
        .map(|r| RoutineCost {
            name: r.name.clone(),
            bank: r.bank,
            addr: r.addr,
            calls: r.calls,
            exclusive_m: r.exclusive_t.saturating_sub(r.idle_t) / T_PER_M,
            inclusive_m: (r.calls > 0).then_some(r.inclusive_t / T_PER_M),
        })
        .collect();
    // A stable sort: ties keep gbcli's order.
    out.sort_by_key(|c| std::cmp::Reverse(c.exclusive_m));
    out.truncate(top as usize);
    out
}

/// [`measure_ticks`], and the profile of each of the ticks `want`, from
/// `from` when one is given.
fn walk(
    serve: &mut Serve,
    probe: &Probe,
    script: &Script,
    from: Option<Start>,
    want: &[u32],
    top: u32,
) -> Result<(Vec<TickCost>, Vec<TickProfile>), MeasureError> {
    let ready = match &probe.ready {
        Some(r) => r.clone(),
        None => probe.counter.reads(0).map_err(MeasureError::Harness)?,
    };
    let first = run(
        serve,
        probe,
        RunArgs {
            from,
            until: Some(ready),
            frames: Some(READY_FRAMES),
            read: probe.reads(),
            ..RunArgs::default()
        },
    );
    let not_ready = MeasureError::NotReady {
        frames: READY_FRAMES,
    };
    let first = match first {
        Err(e) if out_of_frames(&e) => return Err(not_ready),
        Err(e) => return Err(e),
        Ok(r) if !r.reached => return Err(not_ready),
        Ok(r) => r,
    };
    let base = first.stop.counter;
    let mut at = first.stop;
    let mut costs = Vec::with_capacity(script.ticks as usize);
    let mut profiles = Vec::new();
    for tick in 0..script.ticks {
        let until = probe
            .counter
            .reads(base + u64::from(tick) + 1)
            .map_err(MeasureError::Harness)?;
        let writes = script
            .pokes
            .iter()
            .filter(|(t, _)| *t == tick)
            .flat_map(|(_, w)| w.iter().cloned())
            .collect();
        let frames = if at.cut_due { CUT_FRAMES } else { TICK_FRAMES };
        let ran = run(
            serve,
            probe,
            RunArgs {
                until: Some(until),
                frames: Some(frames),
                read: probe.reads(),
                keys: script.keys.get(tick as usize).cloned().unwrap_or_default(),
                writes,
                frame_budget: true,
                // A cut armed in the tick before runs its body before
                // this one: the profile times it, to take it out. A tick
                // asked for is profiled whole, then cut to `top`.
                profile: (at.cut_due || want.contains(&tick)).then_some(ProfileArgs { top: None }),
                ..RunArgs::default()
            },
        );
        let too_long = MeasureError::TickTooLong { tick, frames };
        let ran = match ran {
            Err(e) if out_of_frames(&e) => return Err(too_long),
            Err(e) => return Err(e),
            Ok(r) if !r.reached => return Err(too_long),
            Ok(r) => r,
        };
        let scene_started = match (at.starts, ran.stop.starts) {
            (Some(before), Some(after)) => before != after,
            _ => at.scene != ran.stop.scene,
        };
        if want.contains(&tick) {
            profiles.push(TickProfile {
                tick,
                routines: routine_costs(&ran.routines, top),
            });
        }
        costs.push(TickCost {
            tick,
            scene: at.scene,
            next: ran.stop.scene,
            scene_started,
            display_off: ran.stop.tick_off,
            m: ran.m.saturating_sub(ran.cut_wait),
            cut_wait: ran.cut_wait,
        });
        at = ran.stop;
    }
    Ok((costs, profiles))
}
