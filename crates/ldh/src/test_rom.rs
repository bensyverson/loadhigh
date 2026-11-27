//! `ldh test --on rom` and `--on both`'s machine: the built ROM in gbcli,
//! run tick by tick beside the interpreter (ldh-interp companion.rs)
//! through ldh-oracle's harness, the ROM's state read through the layout
//! map and compared with the interpreter's by ldh-oracle's comparison
//! at power-on (`$ready`) and after every tick. A test's writes between ticks reach the ROM as pokes
//! of the fields they changed (ldh-oracle steps.rs ▸ pokes_between).
//! `display`, `measured` and `sound` are left out of the comparison: the
//! ROM reads them a boundary late (ldh-oracle ▸ run_rom).
//!
//! What a test reads beside the record (ldh-interp observe.rs) is read
//! here (test_rom_reads.rs): `played` and a map cell where the ROM stands
//! (`played` through the byte each `play` sets, `wPlayed_<sfx>`, cleared
//! before each tick); `shown`, `screen` and `tear` once the tick's frame
//! has drained, at the next tick's stop, or at one more tick's when the
//! test ends; `lag` from the frames gbcli counted at the ticks' stops. A
//! test `in` another scene than `start` runs on a ROM built to power on
//! there, and its `power_cycle` swaps the session's copy of that ROM for
//! the start scene's (see `power_cycle`); gbcli boots that build with its
//! keys up, so the next tick presses again the buttons the test still
//! holds (ldh-oracle steps.rs ▸ `Steps::power_cycle`).

use std::path::{Path, PathBuf};

use ldh_gbcli::measure::MeasureError;
use ldh_help::ErrorCode;
use ldh_interp::{Companion, Measure, Observation, RomOutcome};
use ldh_ir::{Address, Button, Layout, TraceRecord, ast, lir};
use ldh_oracle::gbcli::{Plan, Serve, Steps, Symbols, pokes_between, read_memory, write_save_ram};
use ldh_oracle::{FieldValue, Scope, compare};

use crate::build;
use crate::error::CliError;
use crate::test_rom_lines::{Frames, Line};
use crate::test_rom_look::{Looks, TILE_DATA, TILE_DATA_LEN};
use crate::test_rom_reads::{BGP, Facts, MAPS, MAPS_LEN, agree, hex_bytes, judge_measure};

/// One ROM a test can power on: the scene it starts in, and its reads.
struct Machine {
    scene: String,
    rom: PathBuf,
    plan: Plan,
    /// Each sound effect's `played` byte.
    played: Vec<(String, u16)>,
    /// The tears not opted in (`hTearUnallowed`), where the program has a
    /// write queue.
    tear: Option<u16>,
    /// The flag a display-off tick sets (`hTickOff`, ldh-gbcli measure).
    tick_off: Option<u16>,
}

/// A read waiting on a tick's drained frame.
enum Waiting {
    /// What the test read (`shown`, `screen`, `tear`).
    Read(Observation),
    /// The screen's visible cells at the test's end, whose tiles the ROM
    /// must hold the interpreter's pixels in (test_rom_look.rs).
    Look(Vec<(u16, Option<ldh_interp::Cell>)>),
}

/// A test's run: its session, the machine, and its last record on the
/// interpreter's side (the state the ROM holds now, where they agree).
struct Run {
    serve: Serve,
    steps: Steps,
    machine: usize,
    /// The session's own copy of its ROM, when it powers on in a scene
    /// other than `start`: a power cycle boots the ROM on disk, so the
    /// copy is replaced by the start scene's ROM at `power_cycle`, where
    /// the language powers on.
    rom: Option<PathBuf>,
    last: TraceRecord,
    ticks: u32,
    /// The frame (gbcli's VBlanks) at the last tick's stop, and whether
    /// that tick ran with the display off.
    frame: i64,
    off: bool,
    /// The frames lost so far: each tick's frames past its one, but a
    /// display-off tick's and the tick's after one, which waits for the
    /// LCD's first VBlank (`lcd_off`'s, not `lag`'s; 06 ▸ Trace format).
    lag: i64,
    /// Reads waiting on a tick's drained frame: the ticks run when read.
    pending: Vec<(u32, Waiting)>,
    /// Line reads (`scroll_x_at`, `scroll_y_at`, `show_at`) waiting on the
    /// frame their tick published, which is drawn two frames after the
    /// tick's stop (test_rom_lines.rs): each tick runs under gbcli's
    /// raster timeline until none waits.
    lines: Vec<Line>,
    frames: Frames,
}

/// The ROMs a test run builds and every test's machine on them.
pub struct RomCompanion {
    gbcli: PathBuf,
    work: PathBuf,
    layout: Layout,
    machines: Vec<Machine>,
    scope: Scope,
    facts: Facts,
    /// The interpreter's art, which the ROM's tile data is held to.
    looks: Looks,
    run: Option<Run>,
    tests: u32,
}

impl RomCompanion {
    /// The machine for the ROM at `rom` of the game at `path`, its `.sym`
    /// beside it, built as `lir` from `typed`; gbcli's sessions live in
    /// `work`.
    pub fn new(
        path: &str,
        gbcli: &Path,
        work: &Path,
        rom: &Path,
        lir: &lir::Program,
        typed: &ast::Program,
    ) -> Result<RomCompanion, CliError> {
        let layout = ldh_lower::layout_map(lir);
        let store = work.join(".gbcli");
        std::fs::create_dir_all(&store).map_err(|e| build::io_error(&store, &e))?;
        let main = machine(path, rom, lir, &layout)?;
        Ok(RomCompanion {
            gbcli: gbcli.to_owned(),
            work: work.to_owned(),
            scope: compared(main.plan.scope()),
            layout,
            machines: vec![main],
            facts: Facts::new(lir, typed),
            looks: Looks::new(lir, typed),
            run: None,
            tests: 0,
        })
    }

    /// Holds the ROM's tile data to `art`, the art it was made from, from
    /// here on (test_rom_look.rs); a ROM built without art is not.
    pub fn with_art(mut self, art: ldh_interp::Art) -> RomCompanion {
        self.looks.set_art(art);
        self
    }

    /// Adds the ROM at `rom`, built as `lir` to power on in another scene.
    pub fn add_start(
        &mut self,
        path: &str,
        rom: &Path,
        lir: &lir::Program,
    ) -> Result<(), CliError> {
        let m = machine(path, rom, lir, &self.layout)?;
        self.machines.push(m);
        Ok(())
    }

    /// Judges the reads waiting on a drained frame where the ROM stands.
    fn resolve(&mut self) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Ok(());
        };
        if run.pending.is_empty() {
            return Ok(());
        }
        let error = |e: ldh_gbcli::HarnessError| RomOutcome::Error(e.to_string());
        let vram = read_memory(&mut run.serve, MAPS, MAPS_LEN).map_err(error)?;
        let bgp = read_memory(&mut run.serve, BGP, 1).map_err(error)?[0];
        let tear = match self.machines[run.machine].tear {
            Some(at) => {
                let b = read_memory(&mut run.serve, at, 2).map_err(error)?;
                i64::from(u16::from_le_bytes([b[0], b[1]]))
            }
            None => 0,
        };
        for (ticks, o) in std::mem::take(&mut run.pending) {
            let o = match o {
                Waiting::Read(o) => o,
                Waiting::Look(cells) => {
                    let data =
                        read_memory(&mut run.serve, TILE_DATA, TILE_DATA_LEN).map_err(error)?;
                    self.looks.cells(ticks, &cells, &vram, &data)?;
                    continue;
                }
            };
            match o {
                Observation::Shown { text, rows, value } => {
                    let rom = self.facts.shown(&text, &rows, &vram, bgp);
                    let path = format!("shown({text:?})");
                    agree(ticks, &path, value, rom)?;
                }
                Observation::Screen { at, cells, owned } => {
                    for (n, rows) in owned {
                        let tile = self.facts.owned_tile(n).ok_or_else(|| {
                            RomOutcome::Error(format!("owned tile {n}, which the ROM has none of"))
                        })?;
                        let at = ldh_ir::lir::background_address(tile);
                        let got = read_memory(&mut run.serve, at, 16).map_err(error)?;
                        let want: Vec<u8> = rows.iter().flat_map(|&r| [r, r]).collect();
                        if got != want {
                            return Err(RomOutcome::Diverged {
                                tick: ticks,
                                path: format!("screen's owned tile {n} (tile data ${at:04X})"),
                                interpreter: hex_bytes(&want),
                                rom: hex_bytes(&got),
                            });
                        }
                    }
                    for (a, cell) in cells {
                        let want = self.facts.tile(cell).map_err(|why| RomOutcome::Skipped {
                            at: Some(at.clone()),
                            why: format!("`screen` shows {why}"),
                        })?;
                        let got = crate::test_rom_reads::at(&vram, a);
                        if got != Some(want) {
                            return Err(RomOutcome::Diverged {
                                tick: ticks,
                                path: format!("screen's map cell ${a:04X}"),
                                interpreter: format!("tile {want}"),
                                rom: got.map_or_else(|| "absent".into(), |t| format!("tile {t}")),
                            });
                        }
                    }
                }
                Observation::Measure {
                    at,
                    text,
                    cmp,
                    other,
                    measure_left,
                    ..
                } => judge_measure(at, &text, "tear", tear, cmp, other, measure_left)?,
                other => {
                    return Err(RomOutcome::Error(format!(
                        "a read that cannot wait on a drained frame: {other:?}"
                    )));
                }
            }
        }
        Ok(())
    }

    /// More ticks with the buttons held and no pokes, so the reads waiting
    /// on the last tick's drained frame can be made: one for those, and
    /// for a line read as many as it takes its frame to be drawn (at most
    /// [`LINE_DRAIN_TICKS`]).
    fn drain_last(&mut self) -> Result<(), RomOutcome> {
        let mut extra = 0;
        loop {
            let Some(run) = self.run.as_mut() else {
                return Ok(());
            };
            if run.pending.is_empty() && run.lines.is_empty() {
                return Ok(());
            }
            if extra == LINE_DRAIN_TICKS {
                let what = run.lines.first().map_or_else(
                    || "a read".to_owned(),
                    |l| format!("`{}({})` read on tick {}", l.read.word(), l.line, l.ticks),
                );
                return Err(RomOutcome::Skipped {
                    at: None,
                    why: format!("{what}, whose frame was not drawn in {extra} more ticks"),
                });
            }
            extra += 1;
            let m = &self.machines[run.machine];
            let clear: Vec<(u16, u8)> = m.played.iter().map(|&(_, a)| (a, 0)).collect();
            let held = run.steps.held();
            let stop = run
                .steps
                .tick_drawing(
                    &mut run.serve,
                    &m.plan,
                    &held,
                    &[],
                    (&clear, &[]),
                    !run.lines.is_empty(),
                )
                .map_err(|e| RomOutcome::Error(e.to_string()))?;
            run.frames.feed(&stop.drawn, &run.lines);
            run.frames.judge(&mut run.lines)?;
            self.resolve()?;
        }
    }
}

/// The most ticks a test's end runs to draw the frame a line read waits on:
/// the frame is the second to complete after the read's stop, which a tick
/// that lags (a frame lost to a long tick) can push out by one a tick.
const LINE_DRAIN_TICKS: u32 = 8;

/// A ROM `lir` built at `rom`, its symbols read from the `.sym` beside it.
fn machine(
    path: &str,
    rom: &Path,
    lir: &lir::Program,
    layout: &Layout,
) -> Result<Machine, CliError> {
    let sym = rom.with_extension("sym");
    let text = std::fs::read_to_string(&sym).map_err(|e| build::io_error(&sym, &e))?;
    let symbols = Symbols::parse(&text);
    let plan = Plan::new(layout, &symbols)
        .map_err(|e| crate::measure::harness_error(path, MeasureError::Harness(e)))?;
    let played = lir
        .memory
        .symbols
        .iter()
        .filter_map(|s| {
            let sfx = s.name.strip_prefix("wPlayed_")?;
            Some((sfx.to_owned(), s.address))
        })
        .collect();
    let at = |name: &str| symbols.resolve(&Address::symbol(name, 0)).ok();
    Ok(Machine {
        scene: lir.scenes[lir.start].name.clone(),
        rom: rom.to_owned(),
        plan,
        played,
        tear: at("hTearUnallowed"),
        tick_off: at(ldh_gbcli::measure::TICK_OFF),
    })
}

/// `from` and the `.sym` beside it copied over `to` and its `.sym`, which
/// gbcli reads from beside the ROM.
fn copy_rom(from: &Path, to: &Path) -> Result<(), RomOutcome> {
    let copy = |a: &Path, b: &Path| {
        std::fs::copy(a, b)
            .map(drop)
            .map_err(|e| RomOutcome::Error(format!("{}: {e}", a.display())))
    };
    copy(from, to)?;
    copy(&from.with_extension("sym"), &to.with_extension("sym"))
}

/// The paths of `scope` the companion compares: what an `expect` can
/// read, without the reads a boundary late (`display`, `sound`; a
/// record's `measured` is never compared). Left out of the scope rather
/// than the records, so no record is copied each tick.
fn compared(mut scope: Scope) -> Scope {
    scope
        .fields
        .retain(|p| p != "sound" && !p.starts_with("display."));
    scope.empty.retain(|p| !p.starts_with("display."));
    scope
}

fn shown(v: Option<&FieldValue>) -> String {
    v.map_or_else(|| "absent".to_owned(), ToString::to_string)
}

/// The ROM's record `rom` against the interpreter's `interp` at the same
/// point, over `scope` (▸ compared): the first difference is a divergence.
fn judge(scope: &Scope, interp: &TraceRecord, rom: &TraceRecord) -> Result<(), RomOutcome> {
    let c = compare(
        std::slice::from_ref(interp),
        std::slice::from_ref(rom),
        scope,
        "rom",
    );
    // An empty comparison would agree with anything.
    if c.fields == 0 {
        return Err(RomOutcome::Error(
            "the layout names no field the interpreter traces".into(),
        ));
    }
    match c.first() {
        Some(d) => Err(RomOutcome::Diverged {
            tick: d.tick,
            path: d.path.clone(),
            interpreter: shown(d.interpreter.as_ref()),
            rom: shown(d.other.as_ref()),
        }),
        None => Ok(()),
    }
}

impl Companion for RomCompanion {
    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn begin(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        self.end();
        self.tests += 1;
        let Some(machine) = self.machines.iter().position(|m| m.scene == power_on.scene) else {
            return Err(RomOutcome::Skipped {
                at: None,
                why: format!(
                    "it starts in scene {}, which no ROM was built to power on in",
                    power_on.scene
                ),
            });
        };
        let session = format!("test-{}", self.tests);
        let error = |e: ldh_gbcli::HarnessError| RomOutcome::Error(e.to_string());
        let m = &self.machines[machine];
        let rom = if machine == 0 {
            None
        } else {
            let own = self.work.join(format!("{session}.gb"));
            copy_rom(&m.rom, &own)?;
            Some(own)
        };
        let mut serve = Serve::start(
            &self.gbcli,
            &self.work,
            Some((&session, rom.as_deref().unwrap_or(&m.rom))),
        )
        .map_err(error)?;
        let (steps, ready) = Steps::start(&mut serve, &m.plan).map_err(error)?;
        // Power-on's state is compared before any poke or tick, so a test
        // that runs none, or pokes first, still checks where the ROM starts.
        judge(&self.scope, power_on, &ready)?;
        let tiles = read_memory(&mut serve, TILE_DATA, TILE_DATA_LEN).map_err(error)?;
        self.looks.power_on(&tiles, &power_on.scene)?;
        self.run = Some(Run {
            serve,
            steps,
            machine,
            rom,
            last: power_on.clone(),
            ticks: 0,
            frame: 0,
            off: true,
            lag: 0,
            pending: Vec::new(),
            lines: Vec::new(),
            frames: Frames::default(),
        });
        Ok(())
    }

    fn tick(
        &mut self,
        held: &[Button],
        before: &TraceRecord,
        after: &TraceRecord,
    ) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        let m = &self.machines[run.machine];
        let pokes = pokes_between(&m.plan, &run.last, before)
            .map_err(|why| RomOutcome::Skipped { at: None, why })?;
        let clear: Vec<(u16, u8)> = m.played.iter().map(|&(_, a)| (a, 0)).collect();
        let reads: Vec<u16> = m.tick_off.into_iter().collect();
        let stop = run
            .steps
            .tick_drawing(
                &mut run.serve,
                &m.plan,
                held,
                &pokes,
                (&clear, &reads),
                !run.lines.is_empty(),
            )
            .map_err(|e| RomOutcome::Error(e.to_string()))?;
        run.frames.feed(&stop.drawn, &run.lines);
        run.last = after.clone();
        // The first tick's frames are power-on's; a tick lit after a
        // display-off one waits for the LCD's first VBlank.
        let off = stop.reads.first().is_some_and(|&b| b != 0);
        if run.ticks > 0 && !off && !run.off {
            run.lag += (stop.frame - run.frame - 1).max(0);
        }
        run.ticks += 1;
        run.off = off;
        run.frame = stop.frame;
        judge(&self.scope, after, &stop.record)?;
        run.frames.judge(&mut run.lines)?;
        self.resolve()
    }

    fn observe(&mut self, ticks: u32, o: Observation) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        let error = |e: ldh_gbcli::HarnessError| RomOutcome::Error(e.to_string());
        match o {
            Observation::Played { sfx, value } => {
                let m = &self.machines[run.machine];
                let Some(&(_, at)) = m.played.iter().find(|(s, _)| *s == sfx) else {
                    return Err(RomOutcome::Error(format!("no `played` byte for {sfx}")));
                };
                let rom = read_memory(&mut run.serve, at, 1).map_err(error)?[0] != 0;
                agree(ticks, &format!("played({sfx})"), value, rom)
            }
            Observation::Tile {
                map,
                col,
                row,
                kind,
            } => {
                let rom = self
                    .facts
                    .map_kind(&mut run.serve, &run.last.scene, &map, col, row)
                    .map_err(|why| RomOutcome::Skipped { at: None, why })?;
                if u16::from(rom) == kind {
                    return Ok(());
                }
                Err(RomOutcome::Diverged {
                    tick: ticks,
                    path: format!("{map}'s cell ({col}, {row})"),
                    interpreter: format!("kind {kind}"),
                    rom: format!("kind {rom}"),
                })
            }
            Observation::Measure {
                at,
                text,
                which: Measure::Lag,
                cmp,
                other,
                measure_left,
            } => judge_measure(at, &text, "lag", run.lag, cmp, other, measure_left),
            Observation::Line { read, line, value } => {
                if ticks == 0 {
                    return Err(RomOutcome::Skipped {
                        at: None,
                        why: format!(
                            "`{}({line})` read before the first tick, when no frame has been \
                             published for it",
                            read.word()
                        ),
                    });
                }
                if run.lines.is_empty() {
                    run.frames.reset();
                }
                run.lines.push(run.frames.wait(ticks, read, line, value));
                Ok(())
            }
            o => {
                run.pending.push((ticks, Waiting::Read(o)));
                Ok(())
            }
        }
    }

    fn look(
        &mut self,
        ticks: u32,
        cells: Vec<(u16, Option<ldh_interp::Cell>)>,
    ) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        run.pending.push((ticks, Waiting::Look(cells)));
        Ok(())
    }

    fn power_cycle(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        // A read waiting on the last tick's drained frame would need one
        // more tick, which could change the battery's RAM before the cycle.
        if !run.pending.is_empty() || !run.lines.is_empty() {
            return Err(RomOutcome::Skipped {
                at: None,
                why: "a read waiting on a drained frame (`shown`, `screen`, `tear`, a line's \
                      scroll or `show_at`) right before `power_cycle`"
                    .into(),
            });
        }
        // The language powers on in `start` (07): a test's ROM that powers
        // on in its own scene gives way to the start scene's ROM, which
        // gbcli's cycle boots from the session's file, carrying the battery.
        if let Some(own) = &run.rom {
            let start = self
                .machines
                .iter()
                .position(|m| m.scene == power_on.scene)
                .ok_or_else(|| RomOutcome::Skipped {
                    at: None,
                    why: format!(
                        "`power_cycle` powers on in scene {}, which no ROM was built to power on in",
                        power_on.scene
                    ),
                })?;
            copy_rom(&self.machines[start].rom, own)?;
            run.machine = start;
        }
        let m = &self.machines[run.machine];
        let ready = run
            .steps
            .power_cycle(&mut run.serve, &m.plan)
            .map_err(|e| RomOutcome::Error(e.to_string()))?;
        run.last = power_on.clone();
        // Frame numbers start over at power-on, and the first tick's
        // frames are power-on's again (▸ tick); the frames lost so far stay.
        run.ticks = 0;
        run.frame = 0;
        run.off = true;
        judge(&self.scope, power_on, &ready)
    }

    /// The cartridge's save RAM poked to the file's bytes where the ROM
    /// stands, as the interpreter swaps its save memory: what the ROM's
    /// `has_save` and `restore` read from the next tick, and what a
    /// `power_cycle` carries.
    fn load_battery(&mut self, bytes: &[u8]) -> Result<(), RomOutcome> {
        let Some(run) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        write_save_ram(&mut run.serve, bytes).map_err(|e| RomOutcome::Error(e.to_string()))
    }

    fn finish(&mut self) -> Result<(), RomOutcome> {
        let out = self.drain_last();
        self.end();
        out
    }

    fn end(&mut self) {
        self.run = None;
    }
}

/// The ROMs `ldh test --on rom` built for a run, in a folder removed when
/// the run ends: its machine, or the backend's refusal, which each test
/// then reports by name (never a pass).
pub struct RomBuild {
    work: PathBuf,
    built: Result<RomCompanion, String>,
}

impl RomBuild {
    /// The machine, when the program built.
    pub fn companion(&mut self) -> Option<&mut RomCompanion> {
        self.built.as_mut().ok()
    }

    /// The backend's refusal, when it did not.
    pub fn refusal(&self) -> Option<&str> {
        self.built.as_ref().err().map(String::as_str)
    }
}

impl Drop for RomBuild {
    fn drop(&mut self) {
        self.built = Err(String::new());
        let _ = std::fs::remove_dir_all(&self.work);
    }
}

/// Builds the game at `path` (loaded as `g`, checked as `checked`) as
/// `ldh build` does, into a scratch folder, and once more powering on in
/// each other scene a test starts in. A construct the backend refuses
/// (`unsupported`) is the run's refusal; any other failure (no gbcli, art
/// it cannot convert) is the verb's error.
pub fn build_for_tests(
    path: &str,
    g: &crate::game::Game,
    checked: &ldh_check::Checked<'_>,
) -> Result<RomBuild, CliError> {
    let work = build::scratch_dir("ldh-test");
    let rom = work.join("game.gb");
    let mut out = RomBuild {
        work: work.clone(),
        built: Err(String::new()),
    };
    let passes = ldh_opt::Passes::default();
    let refused = |e: CliError| -> Result<String, CliError> {
        if e.code == ldh_help::ErrorCode::Unsupported {
            Ok(format!(
                "the backend does not build the program: {}",
                e.message
            ))
        } else {
            Err(e)
        }
    };
    let built = match build::build_rom(path, g, checked, &rom, &passes, None) {
        Ok(built) => (built.lir, built.art),
        Err(e) => {
            out.built = Err(refused(e)?);
            return Ok(out);
        }
    };
    let (lir, art) = built;
    if lir.scenes.get(lir.start).is_none() {
        return Err(CliError::new(
            ErrorCode::BadRequest,
            format!("{path} has no scene to start, so there is no ROM to test it on"),
            "pass the game's folder, which holds the scene, instead of one of its module files",
        ));
    }
    let Some(typed) = checked.runnable() else {
        return Ok(out);
    };
    let mut companion =
        RomCompanion::new(path, &build::gbcli(), &work, &rom, &lir, typed)?.with_art(art);
    let mut scenes: Vec<&str> = typed
        .tests
        .iter()
        .filter_map(|t| t.scene)
        .map(|s| typed.scenes[s.index()].name.as_str())
        .filter(|s| *s != lir.scenes[lir.start].name)
        .collect();
    scenes.sort_unstable();
    scenes.dedup();
    for (i, scene) in scenes.into_iter().enumerate() {
        let at = work.join(format!("start-{i}.gb"));
        let built = build::build_rom(path, g, checked, &at, &passes, Some(scene))?;
        companion.add_start(path, &at, &built.lir)?;
    }
    out.built = Ok(companion);
    Ok(out)
}
