//! Each tick's cycles on a running ROM, and the worst tick per scene (07 ▸
//! Verbs ▸ `measure`; 06 ▸ Budgets): the measuring half of `ldh measure`,
//! which builds the ROM and renders what this finds.
//!
//! A tick's cost is every CPU cycle gbcli counts as active (not halted)
//! between the stop where the tick counter reads n and the stop where it
//! reads n + 1, from `run`'s frame budget: the tick's own work, the VBlank
//! handler that ran in its frame, the interrupt's dispatch and the main
//! loop's wake. It needs no label in the ROM, so a ROM made by `ldh build`
//! and spike S7's hand-lowered ones are measured alike. A tick in which a
//! scene started applied a `goto`; it is reported apart and never gated
//! (06 ▸ Budgets ▸ A scene-change tick is exempt). A scene started when
//! the ROM's scene-start counter moved, which a `goto` to the current
//! scene (a restart, 04 §3) does too, or, on a ROM that keeps none
//! (S7's), when the scene byte changed. A tick that ran with the display
//! off (the ROM's [`TICK_OFF`]: power-on's first tick, and a scene's first
//! tick after the cut, which draws its picture) is reported apart and
//! never gated too (question 640 (a)); a `goto X seamless` keeps the
//! display on, so its change tick and the new scene's first tick are gated
//! (06 ▸ Budgets, Revision 460). A `cut`'s between-ticks wait (its body
//! and the camera streamer's catch-up, run with the LCD off while the
//! counter stands still, patterns.md Errata 84) falls in the run of the
//! tick after the one that armed it; the run after a stop that reads
//! [`CUT_BODY`] set is profiled, [`CUT_BETWEEN`]'s inclusive cycles are
//! taken out of that tick's figure, and the wait is reported apart and
//! never gated (06 ▸ Budgets, Revision 615).

mod report;
mod run;
mod sources;

pub use report::{Report, SceneChange, SceneReport, TickFigure, report};
pub use run::{measure_ticks, profile_ticks};
pub use sources::{Sections, Source};

use gbcli_protocol::{KeyEvent, WriteArg};
use ldh_ir::{Address, FieldType, Layout, LayoutItem, SCENE_STARTS};
use serde::Serialize;

use crate::HarnessError;

/// The byte ldh-gb's runtime sets as each tick begins, nonzero when the
/// tick runs with the LCD off (queue.asm's `hTickOff`, a `::` label, so
/// the `.sym` carries it). A ROM with no write queue keeps none, and its
/// display never goes off for a tick.
pub const TICK_OFF: &str = "hTickOff";

/// The byte a tick that armed a `cut` leaves set (cut.asm's `wCutBody`, a
/// WRAM word the lowering places, which the `.sym` carries; patterns.md
/// Errata 402): the cut's body runs between it and the next tick.
pub const CUT_BODY: &str = "wCutBody";

/// The routine that runs a `cut`'s between-ticks wait (cut.asm's
/// `CutBetween`): the body, the camera streamer's catch-up and the
/// landing of their writes, with the LCD off and the tick counter still
/// (patterns.md Errata 84).
pub const CUT_BETWEEN: &str = "CutBetween";

/// The ROM's tick counter: where it is and how wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counter {
    U16(u16),
    U32(u16),
}

/// The byte that holds the current scene, and the scenes' names by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneByte {
    pub at: u16,
    pub names: Vec<String>,
}

/// What a measurement reads on the ROM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    /// A gbcli expression that holds once the ROM is ready to tick; the
    /// counter reading 0 when None.
    pub ready: Option<String>,
    pub counter: Counter,
    pub scene: Option<SceneByte>,
    /// The u16 the ROM bumps at every scene start, a restart included
    /// (the layout's `$measured.scene_starts`); a tick that moves it is a
    /// scene change. None for a ROM that keeps none (S7's), whose scene
    /// changes only the scene byte shows.
    pub scene_starts: Option<u16>,
    /// [`TICK_OFF`]'s address; a tick it reads nonzero after ran with the
    /// display off. None for a ROM that keeps none.
    pub tick_off: Option<u16>,
    /// Where the ROM keeps a `cut`'s between-ticks wait; None for a ROM
    /// with no cut.
    pub cut: Option<CutProbe>,
}

/// What a measurement reads to take a `cut`'s between-ticks wait out of
/// the tick whose run carries it (06 ▸ Budgets, Revision 615).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutProbe {
    /// [`CUT_BODY`]'s address: nonzero at a tick's end stop when a cut's
    /// body is due before the next tick.
    pub body: u16,
    /// [`CUT_BETWEEN`]'s address: the routine the profile times.
    pub between: u16,
}

/// The input a measurement runs under, tick by tick from the ready stop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Script {
    pub ticks: u32,
    /// Each tick's key changes, applied as it begins (ldh-oracle's
    /// `key_events`); a tick past the list changes nothing.
    pub keys: Vec<Vec<KeyEvent>>,
    /// Bytes written as a tick begins, by tick.
    pub pokes: Vec<(u32, Vec<WriteArg>)>,
}

/// One tick's cost: the scene it ran in, the scene it left the ROM in, and
/// its active M-cycles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TickCost {
    /// Counted from the ready stop, as a key script's `@N` counts.
    pub tick: u32,
    pub scene: Option<u8>,
    pub next: Option<u8>,
    /// Whether a scene started in the tick: the scene-start counter moved,
    /// as it does for a `goto` to the current scene, which leaves the
    /// scene byte as it was (04 §3).
    pub scene_started: bool,
    /// Whether the tick ran with the display off; None on a ROM that
    /// keeps no [`TICK_OFF`].
    pub display_off: Option<bool>,
    /// Its active M-cycles, the cut's wait before it left out.
    pub m: u64,
    /// The M-cycles of a `cut`'s between-ticks wait that ran before the
    /// tick, in its run: [`CUT_BETWEEN`] (the body and the camera
    /// streamer's catch-up, with the LCD off), 0 for none.
    pub cut_wait: u64,
}

/// One routine's cost in one tick, in M-cycles: what gbcli's profile found
/// for the call target at `addr` of `bank`, `name` its `.sym` label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoutineCost {
    pub name: Option<String>,
    pub bank: u16,
    pub addr: u16,
    pub calls: u64,
    /// Its own active cycles, those of the routines it called left out,
    /// and those it spent halted, as a tick's cost leaves them out.
    pub exclusive_m: u64,
    /// Its own and its callees', the interrupts in them included, and a
    /// wait in HALT too, which the profiler splits out of a routine's own
    /// cycles only. None for a routine no call enters, whose figure runs
    /// the whole profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inclusive_m: Option<u64>,
}

/// The routines that cost the most in tick `tick`, most first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TickProfile {
    pub tick: u32,
    pub routines: Vec<RoutineCost>,
}

/// Why a measurement stopped short.
#[derive(Debug)]
pub enum MeasureError {
    /// gbcli could not run, or refused a request.
    Harness(HarnessError),
    /// The ROM never reached its ready test.
    NotReady { frames: u64 },
    /// A tick did not end within the frames one may take.
    TickTooLong { tick: u32, frames: u64 },
}

impl Counter {
    /// The gbcli expression that holds when the counter reads `n`.
    pub fn reads(self, n: u64) -> Result<String, HarnessError> {
        match self {
            Counter::U16(a) if n <= 0xFFFF => Ok(format!("u16[${a:04X}] == {n}")),
            Counter::U16(_) => Err(HarnessError::Layout(format!(
                "a u16 tick counter cannot count to {n}; measure fewer ticks"
            ))),
            Counter::U32(a) if n <= 0xFFFF_FFFF => Ok(format!(
                "u16[${a:04X}] == {} && u16[${:04X}] == {}",
                n & 0xFFFF,
                a + 2,
                n >> 16
            )),
            Counter::U32(_) => Err(HarnessError::Layout(format!(
                "a u32 tick counter cannot count to {n}"
            ))),
        }
    }

    /// The reads that give its value: the low half, then (u32) the high.
    fn read_exprs(self) -> Vec<String> {
        match self {
            Counter::U16(a) => vec![format!("u16[${a:04X}]")],
            Counter::U32(a) => vec![format!("u16[${a:04X}]"), format!("u16[${:04X}]", a + 2)],
        }
    }

    fn halves(self) -> usize {
        match self {
            Counter::U16(_) => 1,
            Counter::U32(_) => 2,
        }
    }
}

impl CutProbe {
    /// [`CUT_BODY`] and [`CUT_BETWEEN`] by `resolve` as symbols; None
    /// when either is missing (a ROM with no cut).
    fn resolve(resolve: impl Fn(&Address) -> Result<u16, HarnessError>) -> Option<CutProbe> {
        Some(CutProbe {
            body: resolve(&Address::symbol(CUT_BODY, 0)).ok()?,
            between: resolve(&Address::symbol(CUT_BETWEEN, 0)).ok()?,
        })
    }
}

impl Probe {
    /// The probe a layout map names: its `$ready`, its `ticks` (u16 or u32),
    /// its `scene` (an enum) and its `$measured.scene_starts`, each address
    /// resolved by `resolve`, and [`TICK_OFF`], [`CUT_BODY`] and
    /// [`CUT_BETWEEN`] by `resolve` as symbols, None when `resolve` cannot
    /// (a ROM that keeps none).
    pub fn from_layout(
        layout: &Layout,
        resolve: impl Fn(&Address) -> Result<u16, HarnessError>,
    ) -> Result<Probe, HarnessError> {
        let mut ready = None;
        let mut counter = None;
        let mut scene = None;
        let mut scene_starts = None;
        for item in &layout.items {
            match item {
                LayoutItem::Ready(r) => ready = Some(r.clone()),
                LayoutItem::Field { path, spec } if path == "ticks" => {
                    let at = resolve(&spec.address)?;
                    counter = Some(match &spec.ty {
                        FieldType::Scalar(s) if s.bytes() == 2 => Counter::U16(at),
                        FieldType::Scalar(s) if s.bytes() == 4 => Counter::U32(at),
                        other => {
                            return Err(HarnessError::Layout(format!(
                                "the tick counter `ticks` is {other}; a measurement reads u16 or u32"
                            )));
                        }
                    });
                }
                LayoutItem::Field { path, spec } if path == "scene" => {
                    let FieldType::Enum(names) = &spec.ty else {
                        return Err(HarnessError::Layout(format!(
                            "`scene` is {}; a measurement reads it as an enum of the scenes",
                            spec.ty
                        )));
                    };
                    scene = Some(SceneByte {
                        at: resolve(&spec.address)?,
                        names: names.clone(),
                    });
                }
                LayoutItem::Measured(m) => {
                    if let Some((_, a)) = m.iter().find(|(n, _)| *n == SCENE_STARTS) {
                        scene_starts = Some(resolve(a)?);
                    }
                }
                _ => {}
            }
        }
        let counter = counter.ok_or_else(|| {
            HarnessError::Layout("the layout names no tick counter `ticks`".to_owned())
        })?;
        let tick_off = resolve(&Address::symbol(TICK_OFF, 0)).ok();
        Ok(Probe {
            ready,
            counter,
            scene,
            scene_starts,
            tick_off,
            cut: CutProbe::resolve(&resolve),
        })
    }

    /// What each stop reads: the counter, the scene byte, the scene-start
    /// counter, the display-off byte, then the cut's body flag.
    fn reads(&self) -> Vec<String> {
        let mut out = self.counter.read_exprs();
        if let Some(s) = &self.scene {
            out.push(format!("[${:04X}]", s.at));
        }
        if let Some(a) = self.scene_starts {
            out.push(format!("u16[${a:04X}]"));
        }
        if let Some(a) = self.tick_off {
            out.push(format!("[${a:04X}]"));
        }
        if let Some(c) = self.cut {
            out.push(format!("[${:04X}]", c.body));
        }
        out
    }
}
