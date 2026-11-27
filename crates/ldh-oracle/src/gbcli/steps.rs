//! A ROM run a tick at a time, for a driver that chooses each tick's
//! input as it goes (07 ▸ `ldh test --on rom`, whose `hold … until` and
//! `expect within` decide after each tick): the same boundary requests
//! [`super::run_rom`] makes, one per call. A record's `display`,
//! `measured` and `sound` are this boundary's reads, not the next one's
//! as `run_rom` shifts them, since the next tick's input is not known yet.

use std::collections::BTreeSet;

use gbcli_protocol::{Op, PowerCycleArgs, ViewArgs, ViewKind, WriteArg, WriteArgs, WriteKind};
use ldh_ir::{Button, Poke, TraceRecord};

use super::{Boundary, HarnessError, Plan, Serve, boundary_run, keys};
use crate::compare::{FieldValue, flatten, owner_of};

/// A ROM run's position: the next tick and the buttons held into it.
#[derive(Debug)]
pub struct Steps {
    tick: u32,
    held: BTreeSet<Button>,
    /// The ROM's last record, kept only where the plan has union payload
    /// fields: a poke is placed by the variant it holds.
    last: Option<TraceRecord>,
}

impl Steps {
    /// Runs the ROM `serve` holds to the layout's `$ready`, before tick 0:
    /// the run, and the ROM's record there, its power-on state.
    pub fn start(serve: &mut Serve, plan: &Plan) -> Result<(Steps, TraceRecord), HarnessError> {
        let mut args = plan.ready();
        args.read = plan.reads();
        let record = boundary_run(serve, plan, 0, args)?.record;
        let steps = Steps {
            tick: 0,
            held: BTreeSet::new(),
            last: plan.tracks_variants().then(|| record.clone()),
        };
        Ok((steps, record))
    }

    /// The next tick with `held` and `pokes` applied before it: the state
    /// after it.
    pub fn tick(
        &mut self,
        serve: &mut Serve,
        plan: &Plan,
        held: &[Button],
        pokes: &[Poke],
    ) -> Result<TraceRecord, HarnessError> {
        self.tick_writing(serve, plan, held, pokes, &[], &[])
            .map(|s| s.record)
    }

    /// [`Steps::tick`], with `raw` bytes written after the pokes (a byte
    /// the harness clears before each tick, which no layout path names)
    /// and the bytes at `reads` read at the stop besides the plan's,
    /// and the frame the tick's stop fell in.
    pub fn tick_writing(
        &mut self,
        serve: &mut Serve,
        plan: &Plan,
        held: &[Button],
        pokes: &[Poke],
        raw: &[(u16, u8)],
        reads: &[u16],
    ) -> Result<Stop, HarnessError> {
        self.tick_drawing(serve, plan, held, pokes, (raw, reads), false)
    }

    /// [`Steps::tick_writing`] (`raw` and `reads` as a pair), with `draw`
    /// asking gbcli for the raster timeline of the run, so the stop's
    /// `drawn` lists the lines the machine drew from the last stop to this
    /// one: LCDC and the scroll each line began with.
    pub fn tick_drawing(
        &mut self,
        serve: &mut Serve,
        plan: &Plan,
        held: &[Button],
        pokes: &[Poke],
        (raw, reads): (&[(u16, u8)], &[u16]),
        draw: bool,
    ) -> Result<Stop, HarnessError> {
        let now: BTreeSet<Button> = held.iter().copied().collect();
        let events = keys::changes(&self.held, &now);
        let mut args = plan.boundary_at(self.tick, events, pokes, self.last.as_ref())?;
        args.writes.extend(raw.iter().map(|&(at, v)| WriteArg {
            kind: WriteKind::Poke,
            target: format!("${at:04X}"),
            bytes: vec![v],
        }));
        args.read
            .extend(reads.iter().map(|a| format!("[${a:04X}]")));
        args.raster = draw;
        let Boundary {
            record,
            frame,
            extra,
            drawn,
        } = boundary_run(serve, plan, self.tick, args)?;
        self.held = now;
        self.tick += 1;
        self.last = plan.tracks_variants().then(|| record.clone());
        let reads = extra.into_iter().map(|v| v as u8).collect();
        Ok(Stop {
            record,
            frame,
            reads,
            drawn,
        })
    }

    /// Turns the machine off and on, keeping the cartridge's battery RAM
    /// and the buttons held (gbcli's `power_cycle`), and runs it to the
    /// layout's `$ready` again: the ROM's record there, its power-on
    /// state, with the next tick tick 0 again.
    pub fn power_cycle(
        &mut self,
        serve: &mut Serve,
        plan: &Plan,
    ) -> Result<TraceRecord, HarnessError> {
        let body = serve.call(Op::PowerCycle(PowerCycleArgs::default()))?;
        // gbcli keeps the held keys across a cycle of the same ROM, but a
        // cycle into another build (a test's ROM swapped for the start
        // scene's, ldh test_rom.rs) starts a machine that carries only the
        // battery, its keys up: the next tick presses again what the run
        // still holds (leaf `Oip0GD`).
        if body.power_cycle.as_ref().is_some_and(|p| p.rom_rebuilt) {
            self.held.clear();
        }
        let mut args = plan.ready();
        args.read = plan.reads();
        let record = boundary_run(serve, plan, 0, args)?.record;
        self.tick = 0;
        self.last = plan.tracks_variants().then(|| record.clone());
        Ok(record)
    }

    /// The buttons held into the next tick.
    pub fn held(&self) -> Vec<Button> {
        self.held.iter().copied().collect()
    }
}

/// A tick's stop: the state after it, and the frame (gbcli's VBlanks
/// since power-on) the stop fell in.
#[derive(Clone, Debug)]
pub struct Stop {
    pub record: TraceRecord,
    pub frame: i64,
    /// The bytes `tick_writing` was asked to read, in order.
    pub reads: Vec<u8>,
    /// The frames drawn since the last stop, gbcli's `drawn` (a frame at
    /// each end may be partial: `first_line` past 0, or fewer than 144
    /// lines); empty unless the tick was asked to draw (`tick_drawing`).
    pub drawn: Vec<gbcli_protocol::RasterFrameScroll>,
}

/// `len` bytes from `at` where the ROM stands, as gbcli's `view memory`
/// reads them; a byte never written reads as its power-on value (VRAM a
/// program never wrote).
pub fn read_memory(serve: &mut Serve, at: u16, len: u32) -> Result<Vec<u8>, HarnessError> {
    view_memory(serve, at, len, true)
}

/// The data of `tiles` background tiles from id `first`, one after the
/// other, where the ROM stands: ids 0 to 127 lie at `$9000` and 128 to
/// 255 at `$8800` (LCDC bit 4 clear), so a range across 127 and 128 is
/// two reads.
pub fn read_background_tiles(
    serve: &mut Serve,
    first: u16,
    tiles: usize,
) -> Result<Vec<u8>, HarnessError> {
    let mut out = Vec::with_capacity(tiles * usize::from(ldh_ir::lir::TILE_BYTES));
    for (address, _, n) in ldh_ir::lir::background_runs(first, tiles) {
        let bytes = n as u32 * u32::from(ldh_ir::lir::TILE_BYTES);
        out.extend(read_memory(serve, address, bytes)?);
    }
    Ok(out)
}

/// The cartridge's save RAM made `bytes` where the ROM stands, from its
/// first byte, as a `.sav` of it holds them (a test's `sav`, 07 ▸ `ldh
/// test`): gbcli pokes each 8 KiB bank by its `sram:` offset, the backing
/// memory with no side effect, whether or not the program has enabled
/// the RAM. gbcli refuses an offset past the cartridge's RAM.
pub fn write_save_ram(serve: &mut Serve, bytes: &[u8]) -> Result<(), HarnessError> {
    let writes = (bytes.chunks(BANK_BYTES).enumerate())
        .map(|(bank, chunk)| WriteArg {
            kind: WriteKind::Poke,
            target: format!("sram:0x{:04X}", bank * BANK_BYTES),
            bytes: chunk.to_vec(),
        })
        .collect();
    serve.call(Op::Write(WriteArgs { writes }))?;
    Ok(())
}

/// A save RAM bank's bytes, `$A000`–`$BFFF`.
const BANK_BYTES: usize = 0x2000;

/// [`read_memory`], a never-written byte read as its power-on value only
/// where `allow_uninit` says so (else gbcli refuses the view).
pub(super) fn view_memory(
    serve: &mut Serve,
    at: u16,
    len: u32,
    allow_uninit: bool,
) -> Result<Vec<u8>, HarnessError> {
    let mut args = ViewArgs::new(ViewKind::Memory);
    args.addr = Some(format!("${at:04X}"));
    args.len = Some(len);
    args.allow_uninit = allow_uninit;
    let body = serve.call(Op::View(args))?;
    body.memory
        .map(|m| m.bytes)
        .ok_or_else(|| HarnessError::Pipe(format!("`view memory` at ${at:04X} read nothing")))
}

/// The pokes that carry the compared changes from `prev` to `now`, two
/// records of one machine between ticks, to another machine at `prev`;
/// or why they cannot: a changed path `plan` does not read (so cannot
/// write), an actor that began or ended, or a scene that changed.
pub fn pokes_between(
    plan: &Plan,
    prev: &TraceRecord,
    now: &TraceRecord,
) -> Result<Vec<Poke>, String> {
    if same_compared(prev, now) {
        return Ok(Vec::new());
    }
    let (a, b) = (flatten(prev), flatten(now));
    let mut pokes = Vec::new();
    for (path, v) in &b {
        if path == "ticks" || a.get(path) == Some(v) {
            continue;
        }
        let Some(old) = a.get(path) else {
            let who = owner_of(path).unwrap_or(path);
            return Err(format!("it spawns {who}, which no poke can"));
        };
        let (FieldValue::Int(raw), FieldValue::Int(_)) = (v, old) else {
            return Err(format!("it changes {path} to {v}, which no poke can"));
        };
        if !plan.fields.iter().any(|f| &f.path == path) {
            return Err(format!("it writes {path}, which the layout does not place"));
        }
        pokes.push(Poke {
            path: path.clone(),
            raw: *raw,
        });
    }
    if let Some(path) = a.keys().find(|p| !b.contains_key(*p)) {
        let who = owner_of(path).unwrap_or(path);
        return Err(format!("it ends {who}, which no poke can"));
    }
    Ok(pokes)
}

/// Whether two records agree on every part [`flatten`] reads but the
/// tick: then they need no poke. Compared in place, since flattening a
/// record of thousands of leaves (an array's elements, question 925) on
/// every tick, though the test wrote nothing, doubled a run's time.
fn same_compared(a: &TraceRecord, b: &TraceRecord) -> bool {
    a.vars == b.vars
        && a.scene_fields == b.scene_fields
        && a.actors == b.actors
        && a.pools == b.pools
        && a.camera == b.camera
        && a.rng == b.rng
        && a.maps == b.maps
        && a.bands == b.bands
        && a.display == b.display
        && a.sound.as_ref().filter(|w| !w.is_empty()) == b.sound.as_ref().filter(|w| !w.is_empty())
        && a.stream.as_ref().map(|s| &s.sprites) == b.stream.as_ref().map(|s| &s.sprites)
        && a.scene == b.scene
}
