//! The `dmg` target's harness: gbcli, driven through `gbcli serve` (ldh-gbcli) in its
//! own protocol crate's types (07 ▸ How `ldh` talks to gbcli). `ldh` never
//! defines a twin of a gbcli wire type. A ROM run becomes a trace whose
//! records hold what the layout names, for [`crate::compare`].

mod blocks;
mod decode;
mod drain;
mod keys;
mod plan;
mod steps;
mod symbols;

// The process and the protocol framing are ldh-gbcli's (rulings ▸ Eighty-eighth
// round 18); the harness re-exports them so a run needs one import.
pub use keys::key_events;
pub use ldh_gbcli::{
    FoundProtocol, HarnessError, Serve, build_deadline, build_sources, check_protocol,
};
pub use plan::Plan;
pub use steps::{Steps, Stop, pokes_between, read_background_tiles, read_memory, write_save_ram};
pub use symbols::Symbols;

use gbcli_protocol::{ErrorCode, Op};
use ldh_ir::{Input, TraceRecord};

/// Runs the ROM `serve` was started on for `input`: one request to the
/// layout's `$ready`, then one per tick boundary, each applying that
/// tick's key changes and pokes, running until the tick counter reads the
/// next tick and reading every byte the layout names
/// (`project/design/trace.md` ▸ Boundary protocol). Record k is the state
/// after tick k − 1.
///
/// A layout with `$display` reads one boundary more: the drain that
/// applies tick k − 1's frame runs after record k's stop, so record k's
/// `display` and `measured` are the next boundary's reads (06 ▸ Trace
/// format; S0's retired `compare.py`). A layout with `$sound` does the same:
/// a tick's sound step runs in the VBlank after it publishes, so record
/// k's `sound` is the sound step's writes in the next boundary's audio
/// log. `measured.lag` is the frames the run
/// has lost since the first boundary.
pub fn run_rom(
    serve: &mut Serve,
    plan: &Plan,
    input: &Input,
) -> Result<Vec<TraceRecord>, HarnessError> {
    run_rom_observed(serve, plan, input, &mut |_, _| Ok(()))
}

/// [`run_rom`], calling `observe(tick, serve)` after each boundary run
/// (tick 0 to `input.ticks` + the drain's extra boundary, if the layout
/// has one), so a caller can read the machine where each prefix of the
/// run would have stopped without rerunning the prefix.
pub fn run_rom_observed(
    serve: &mut Serve,
    plan: &Plan,
    input: &Input,
    observe: &mut dyn FnMut(u32, &mut Serve) -> Result<(), HarnessError>,
) -> Result<Vec<TraceRecord>, HarnessError> {
    // A plan with union payload fields places a poke by the variant the
    // machine holds, so power-on's state is read where tick 0 may poke.
    let mut ready = None;
    if plan.tracks_variants() {
        let mut args = plan.ready();
        args.read = plan.reads();
        ready = Some(boundary_run(serve, plan, 0, args)?.record);
    } else {
        serve.call(Op::Run(plan.ready()))?;
    }
    let late = u32::from(plan.reads_after_drain());
    let mut records = Vec::with_capacity((input.ticks + late) as usize);
    let events = key_events(input)
        .into_iter()
        .chain(std::iter::repeat(Vec::new()));
    for (tick, keys) in (0..input.ticks + late).zip(events) {
        let pokes = input
            .pokes
            .iter()
            .filter(|g| g.tick == tick)
            .flat_map(|g| g.pokes.iter().cloned())
            .collect::<Vec<_>>();
        let at = records.last().or(ready.as_ref());
        records.push(boundary_record(serve, plan, tick, keys, &pokes, at)?);
        observe(tick, serve)?;
    }
    let base = records.first().and_then(|r| r.measured).map(|m| m.lag);
    for r in &mut records {
        if let (Some(m), Some(base)) = (r.measured.as_mut(), base) {
            m.lag = u32::from((m.lag as u16).wrapping_sub(base as u16));
        }
    }
    if late == 1 {
        for k in 0..input.ticks as usize {
            records[k].display = records[k + 1].display;
            records[k].measured = records[k + 1].measured;
            records[k].sound = records[k + 1].sound.take();
        }
        records.pop();
    }
    Ok(records)
}

/// Tick `tick`'s boundary run with its key changes and pokes, decoded:
/// the state after the tick, its `sound` the audio log of this boundary.
pub(super) fn boundary_record(
    serve: &mut Serve,
    plan: &Plan,
    tick: u32,
    keys: Vec<gbcli_protocol::KeyEvent>,
    pokes: &[ldh_ir::Poke],
    at: Option<&TraceRecord>,
) -> Result<TraceRecord, HarnessError> {
    let args = plan.boundary_at(tick, keys, pokes, at)?;
    boundary_run(serve, plan, tick, args).map(|b| b.record)
}

/// A boundary's run, decoded: the record, the frame its stop fell in
/// (gbcli's VBlanks since power-on), the values of the reads its args
/// add past the plan's, and the lines drawn during it when it asked for
/// gbcli's raster timeline (`RunArgs::raster`).
pub(super) struct Boundary {
    pub record: TraceRecord,
    pub frame: i64,
    pub extra: Vec<i64>,
    pub drawn: Vec<gbcli_protocol::RasterFrameScroll>,
}

/// A boundary's run of `args` decoded ([`Boundary`]).
pub(super) fn boundary_run(
    serve: &mut Serve,
    plan: &Plan,
    tick: u32,
    args: gbcli_protocol::RunArgs,
) -> Result<Boundary, HarnessError> {
    let boundary = args.frames == Some(plan::BOUNDARY_FRAMES);
    let result = serve.call(Op::Run(args)).map_err(|e| match e {
        HarnessError::Gbcli { error, .. }
            if boundary && error.code == ErrorCode::BudgetExhausted =>
        {
            HarnessError::TickTooLong {
                tick,
                frames: plan::BOUNDARY_FRAMES,
                error,
            }
        }
        e => e,
    })?;
    let frame = result.stop.as_ref().map_or(0, |s| s.time.frame);
    let drawn = result.raster.map(|r| r.drawn).unwrap_or_default();
    let log = result.audio.as_ref().and_then(|a| a.log.as_deref());
    let sound = plan.sound_writes(log.unwrap_or_default());
    let values = result
        .reads
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            r.value.ok_or_else(|| {
                HarnessError::Pipe(format!(
                    "tick {tick}: `{}` read no value: {:?}",
                    r.expr, r.error
                ))
            })
        })
        .collect::<Result<Vec<i64>, _>>()?;
    let extra = values.get(plan.expr_count()..).unwrap_or_default().to_vec();
    // Each block's bytes where the run stopped, as its read expressions
    // would have read them: a byte never written is an error, not its
    // power-on value.
    let blocks = plan
        .blocks()
        .into_iter()
        .map(|(at, len)| steps::view_memory(serve, at, u32::from(len), false))
        .collect::<Result<Vec<_>, _>>()?;
    let exprs = values.get(..plan.expr_count()).unwrap_or(&values);
    let mut record = plan.decode(&plan.splice(exprs, &blocks)?)?;
    record.sound = sound.filter(|w| !w.is_empty());
    // Each canvas's buffer and dirty bits, its record computed here, so
    // the ROM computes nothing for the trace (06 ▸ Trace format ▸
    // Canvases in the trace). A scene's own canvas outside its scene is
    // another arm's bytes, maybe never written; `$scoped` leaves it
    // uncompared there.
    if !plan.canvases.is_empty() {
        let mut out = std::collections::BTreeMap::new();
        for c in &plan.canvases {
            let buffer = steps::view_memory(serve, c.buffer, u32::from(c.bytes), true)?;
            let dirty = steps::view_memory(serve, c.dirty, u32::from(c.dirty_bytes()), true)?;
            out.insert(c.name.clone(), c.record(&buffer, &dirty));
        }
        record.canvases = Some(out);
    }
    Ok(Boundary {
        record,
        frame,
        extra,
        drawn,
    })
}
