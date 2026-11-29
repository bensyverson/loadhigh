//! `ldh measure [PATH] [--logic-ticks N] [--keys …] [--keys-file f]
//! [--target T] [--deny-warnings] [--wall-guard SECONDS] [--json] [--]`
//! (07 ▸ Verbs, the Act row): the game built as `ldh build` builds it, run
//! in gbcli under the key script, and the worst tick per scene reported
//! against the frame. The measuring is ldh-gbcli's
//! ([`ldh_gbcli::measure`]); this module reads the flags, builds the ROM
//! into a folder of its own, places each overrun warning at its scene's
//! declaration, and renders.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gbcli_protocol::{ErrorBody, WallGuardSeconds};
use ldh_diag::text::{Color, render};
use ldh_diag::{Code, Diagnostic};
use ldh_gbcli::measure::{
    MeasureError, Probe, Report, Script, Sections, Source, TickProfile, measure_ticks,
    profile_ticks, report,
};
use ldh_gbcli::{HarnessError, Serve};
use ldh_help::{ErrorCode, ExitCode, Verb};
use ldh_interp::DEFAULT_LOGIC_TICKS;
use ldh_ir::Input;
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;
use ldh_target::Target;
use serde::Serialize;

use crate::args::UsageError;
use crate::error::CliError;
use crate::{Output, build, envelope, game};

/// `ldh measure`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeasureArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    pub json: bool,
    pub logic_ticks: Option<u32>,
    pub keys: Vec<String>,
    pub keys_file: Option<String>,
    pub deny_warnings: bool,
    pub wall_guard: Option<WallGuardSeconds>,
    /// The optimization passes the ROM is built with.
    pub passes: ldh_opt::Passes,
    /// The tick whose top routines the report shows, overruns or not.
    pub profile: Option<u32>,
    /// How many routines each list shows (default [`TOP_ROUTINES`]).
    pub top: Option<u32>,
}

/// 07's flags this `ldh` has not built: one scene's figures alone.
const NOT_BUILT: [&str; 1] = ["--scene"];

pub fn parse(rest: &[String]) -> Result<MeasureArgs, UsageError> {
    let mut out = MeasureArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    let verb = Verb::Measure;
    let value = |args: &mut std::slice::Iter<'_, String>, flag: &str| {
        args.next()
            .cloned()
            .ok_or_else(|| UsageError::MissingValue {
                verb,
                flag: flag.to_owned(),
            })
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            _ if flags_end || !arg.starts_with('-') || arg == "-" => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            "--deny-warnings" => out.deny_warnings = true,
            "--logic-ticks" => {
                let v = value(&mut args, "--logic-ticks")?;
                out.logic_ticks = Some(v.parse().map_err(|_| UsageError::BadValue {
                    flag: "--logic-ticks".into(),
                    message: format!("--logic-ticks takes a count of ticks, not `{v}`"),
                })?);
            }
            "--keys" => out.keys.push(value(&mut args, "--keys")?),
            crate::args::PASSES => {
                out.passes = crate::args::passes(&value(&mut args, crate::args::PASSES)?)?;
            }
            "--keys-file" => out.keys_file = Some(value(&mut args, "--keys-file")?),
            "--wall-guard" => {
                let v = value(&mut args, "--wall-guard")?;
                out.wall_guard = Some(v.parse().map_err(|e| UsageError::BadValue {
                    flag: "--wall-guard".into(),
                    message: e,
                })?);
            }
            "--target" => {
                let given = value(&mut args, "--target")?;
                out.target = Some(
                    given
                        .parse()
                        .map_err(|_| UsageError::UnknownTarget { given })?,
                );
            }
            "--profile" => {
                let v = value(&mut args, "--profile")?;
                out.profile = Some(v.parse().map_err(|_| UsageError::BadValue {
                    flag: "--profile".into(),
                    message: format!("--profile takes a tick number, not `{v}`"),
                })?);
            }
            "--top" => {
                let v = value(&mut args, "--top")?;
                out.top = Some(v.parse().map_err(|_| UsageError::BadValue {
                    flag: "--top".into(),
                    message: format!("--top takes a count of routines, not `{v}`"),
                })?);
            }
            flag if NOT_BUILT.contains(&flag) => {
                return Err(UsageError::FlagNotBuilt {
                    verb,
                    flag: flag.to_owned(),
                });
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

/// The folder a measurement builds and runs in, removed when it ends.
pub(crate) struct Work(pub(crate) PathBuf);

impl Work {
    pub(crate) fn new() -> Work {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Work(std::env::temp_dir().join(format!("ldh-measure-{}-{nanos}", std::process::id())))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Serialize)]
struct Measured<'a> {
    target: &'a str,
    logic_ticks: u32,
    frame_m: u64,
    scenes: &'a [ldh_gbcli::measure::SceneReport],
    /// Each overran scene's worst tick's costliest routines (W-TICK-OVERRAN
    /// points here); absent when no scene overran.
    #[serde(skip_serializing_if = "<[Top]>::is_empty")]
    top: &'a [Top],
    /// The tick `--profile` asked for, its costliest routines; absent
    /// without the flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    profile: Option<Profiled>,
    unapplied_keys: &'a [String],
}

/// How many routines a worst tick's breakdown lists.
const TOP_ROUTINES: u32 = 8;

/// One overran scene's worst tick: its costliest routines, most exclusive
/// cycles first, each as the declaration its code was lowered from.
#[derive(Serialize)]
struct Top {
    scene: String,
    tick: u32,
    routines: Vec<TopRoutine>,
}

/// One tick's costliest routines, for `--profile`: the tick and the rows
/// an overran scene's list carries.
#[derive(Serialize)]
struct Profiled {
    tick: u32,
    routines: Vec<TopRoutine>,
}

#[derive(Serialize)]
struct TopRoutine {
    /// The `.sym` label at the routine's entry.
    name: Option<String>,
    /// The section the linker's map puts its address in, named as ldh-gb
    /// emitted it; none for an address no section holds.
    source: Option<Source>,
    calls: u64,
    exclusive_m: u64,
    inclusive_m: u64,
}

/// The breakdown of each overran scene's worst tick, found by running the
/// ROM again with gbcli's profile on for those ticks.
fn tops(
    serve: &mut Serve,
    probe: &Probe,
    script: &Script,
    r: &Report,
    map: &Sections,
    top: u32,
) -> Result<Vec<Top>, MeasureError> {
    let overruns = r.overruns();
    let ticks: Vec<u32> = overruns.iter().map(|(_, w)| w.tick).collect();
    if ticks.is_empty() {
        return Ok(Vec::new());
    }
    let profiles: Vec<TickProfile> = profile_ticks(serve, probe, script, &ticks, top)?;
    Ok(overruns
        .iter()
        .filter_map(|(scene, w)| {
            let p = profiles.iter().find(|p| p.tick == w.tick)?;
            Some(Top {
                scene: (*scene).to_owned(),
                tick: w.tick,
                routines: top_routines(&p.routines, map),
            })
        })
        .collect())
}

/// One tick's routines as the report lists them, each with the declaration
/// its code came from.
fn top_routines(routines: &[ldh_gbcli::measure::RoutineCost], map: &Sections) -> Vec<TopRoutine> {
    routines
        .iter()
        .map(|c| TopRoutine {
            name: c.name.clone(),
            // The file's own name: the map holds the path the build was
            // given, which a reader of the report has no use for.
            source: map.locate(c.bank, c.addr).map(|s| Source {
                file: std::path::Path::new(&s.file)
                    .file_name()
                    .map_or(s.file.clone(), |n| n.to_string_lossy().into_owned()),
                ..s.clone()
            }),
            calls: c.calls,
            exclusive_m: c.exclusive_m,
            inclusive_m: c.inclusive_m,
        })
        .collect()
}

pub fn measure_verb(a: &MeasureArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let g = game::load(path, a.target)?;
    let checked = game::check(path, &g)?;
    let events = game::keys(&a.keys, a.keys_file.as_deref())?;
    let logic_ticks = a.logic_ticks.unwrap_or(DEFAULT_LOGIC_TICKS);
    let keys = ldh_interp::key_changes(&events, logic_ticks);
    let input = Input {
        ticks: logic_ticks,
        keys: keys.changes,
        pokes: Vec::new(),
    };
    // gbcli would mask one of the pair on the ROM (D-KEYS-OPPOSING).
    ldh_interp::refuse_opposing(&input).map_err(|e| game::run_error(&e))?;
    let work = Work::new();
    let rom = work.0.join("game.gb");
    let layout = build::build_into(path, &g, &checked, &rom, &a.passes)?.layout;
    let store = work.0.join(".gbcli");
    std::fs::create_dir_all(&store).map_err(|e| build::io_error(&store, &e))?;
    let sym = rom.with_extension("sym");
    let sym_text = std::fs::read_to_string(&sym).map_err(|e| build::io_error(&sym, &e))?;
    let symbols = ldh_oracle::gbcli::Symbols::parse(&sym_text);
    let probe = Probe::from_layout(&layout, |addr| symbols.resolve(addr))
        .map_err(|e| harness_error(path, MeasureError::Harness(e)))?;
    let script = Script {
        ticks: logic_ticks,
        keys: ldh_oracle::gbcli::key_events(&input),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&build::gbcli(), &work.0, Some(("measure", &rom)))
        .map_err(|e| harness_error(path, MeasureError::Harness(e)))?;
    serve.set_wall_guard(a.wall_guard);
    let costs = measure_ticks(&mut serve, &probe, &script).map_err(|e| harness_error(path, e))?;
    let names = probe.scene.as_ref().map_or(&[][..], |s| &s.names[..]);
    let frame_m = frame_m(g.target);
    let r = report(&costs, names, frame_m);
    let map = std::fs::read_to_string(rom.with_extension("map")).unwrap_or_default();
    let sections = Sections::parse(&map);
    let top_n = a.top.unwrap_or(TOP_ROUTINES);
    let top = tops(&mut serve, &probe, &script, &r, &sections, top_n)
        .map_err(|e| harness_error(path, e))?;
    let profile = match a.profile {
        Some(tick) => {
            if tick >= logic_ticks {
                return Err(UsageError::BadValue {
                    flag: "--profile".into(),
                    message: format!(
                        "tick {tick} is past the {logic_ticks} logic ticks measured; \
                         raise --logic-ticks or name a lower tick"
                    ),
                }
                .into());
            }
            let p = profile_ticks(&mut serve, &probe, &script, &[tick], top_n)
                .map_err(|e| harness_error(path, e))?;
            p.into_iter().next().map(|p| Profiled {
                tick,
                routines: top_routines(&p.routines, &sections),
            })
        }
        None => None,
    };
    drop(serve);
    let warnings = overrun_warnings(&r, &g.parses);
    let unapplied: Vec<String> = keys.unapplied.iter().map(|e| e.to_string()).collect();
    let mut lines: Vec<String> = warnings
        .iter()
        .map(|d| render(d, Color::Never).trim_end().to_owned())
        .collect();
    let mut stderr: String = lines.iter().map(|w| format!("{w}\n")).collect();
    if !unapplied.is_empty() {
        let w = format!(
            "not applied, at or past tick {logic_ticks}: {}",
            unapplied.join(" ")
        );
        stderr.push_str(&format!("warning: {w}\n"));
        lines.push(w);
    }
    let exit = if a.deny_warnings && !warnings.is_empty() {
        ExitCode::No
    } else {
        ExitCode::Success
    };
    let result = Measured {
        target: g.target.name(),
        logic_ticks,
        frame_m,
        scenes: &r.scenes,
        top: &top,
        profile,
        unapplied_keys: &unapplied,
    };
    if a.json {
        return Ok(Output {
            stdout: envelope::ok_warning(&result, &lines),
            stderr: String::new(),
            exit,
        });
    }
    Ok(Output {
        stdout: text(
            path,
            g.target.name(),
            logic_ticks,
            &r,
            &top,
            result.profile.as_ref(),
        ),
        stderr,
        exit,
    })
}

/// The frame in M-cycles: the target's T-cycles a frame, four to an
/// M-cycle at single speed.
pub fn frame_m(target: Target) -> u64 {
    u64::from(target.profile().frame_rate.cycles_per_frame) / 4
}

/// `n` with a comma between each group of three digits, as 08's messages
/// write cycle counts.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn share(per_mille: u64) -> String {
    format!("{}.{}%", per_mille / 10, per_mille % 10)
}

/// One line per scene, its exempt ticks (scene changes and display-off
/// ticks) and its cuts' between-ticks waits indented under it in tick
/// order.
fn text(
    path: &str,
    target: &str,
    logic_ticks: u32,
    r: &Report,
    top: &[Top],
    profile: Option<&Profiled>,
) -> String {
    let mut out = format!(
        "measured {path} on {target}: {logic_ticks} logic ticks, frame {} M-cycles\n",
        thousands(r.frame_m)
    );
    for s in &r.scenes {
        match &s.worst {
            Some(w) => out.push_str(&format!(
                "scene {}: worst tick {}, {} M-cycles ({}), of {} ticks",
                s.scene,
                w.tick,
                thousands(w.m),
                share(w.per_mille),
                s.ticks
            )),
            None => out.push_str(&format!("scene {}: not reached", s.scene)),
        }
        if s.overran > 0 {
            out.push_str(&format!("; {} over the frame", s.overran));
        }
        out.push('\n');
        let changes = s.changes.iter().map(|c| {
            (
                c.tick,
                format!(
                    "  scene change at tick {} to {}: {} M-cycles ({}), exempt\n",
                    c.tick,
                    c.to,
                    thousands(c.m),
                    share(c.per_mille)
                ),
            )
        });
        let off = s.display_off.iter().map(|f| {
            (
                f.tick,
                format!(
                    "  display-off tick {}: {} M-cycles ({}), exempt\n",
                    f.tick,
                    thousands(f.m),
                    share(f.per_mille)
                ),
            )
        });
        let waits = s.cut_waits.iter().map(|f| {
            (
                f.tick,
                format!(
                    "  cut's wait before tick {}: {} M-cycles ({}), exempt\n",
                    f.tick,
                    thousands(f.m),
                    share(f.per_mille)
                ),
            )
        });
        // A wait runs before its tick, so it sorts before a change or a
        // display-off tick of the same number.
        let mut apart: Vec<(u32, String)> = waits.chain(changes).chain(off).collect();
        apart.sort_by_key(|(tick, _)| *tick);
        for (_, line) in apart {
            out.push_str(&line);
        }
        if let Some(t) = top.iter().find(|t| t.scene == s.scene) {
            out.push_str(&top_lines(t));
        }
    }
    if let Some(p) = profile {
        out.push_str(&profile_lines(p));
    }
    out
}

/// A worst tick's costliest routines, one a line: its own M-cycles, then
/// with its callees', its calls, and the declaration it came from.
fn top_lines(t: &Top) -> String {
    let mut out = format!(
        "  top routines in scene {}, tick {} (M-cycles: own, with callees; – where no call enters it):\n",
        t.scene, t.tick
    );
    routine_rows(&mut out, &t.routines);
    out
}

/// The tick `--profile` asked for, in the frame or over it.
fn profile_lines(p: &Profiled) -> String {
    let mut out = format!(
        "  profile of tick {} (M-cycles: own, with callees; – where no call enters it):\n",
        p.tick
    );
    routine_rows(&mut out, &p.routines);
    out
}

/// Each routine as one line, most exclusive cycles first.
fn routine_rows(out: &mut String, routines: &[TopRoutine]) {
    for r in routines {
        let what = match (&r.source, &r.name) {
            (Some(s), _) => format!("{}:{} {}", s.file, s.line, s.what),
            (None, Some(n)) => n.clone(),
            (None, None) => "(no label)".to_owned(),
        };
        out.push_str(&format!(
            "    {:>7} {:>7}  {} ({} {})\n",
            thousands(r.exclusive_m),
            if r.calls == 0 {
                "–".to_owned()
            } else {
                thousands(r.inclusive_m)
            },
            what,
            r.calls,
            if r.calls == 1 { "call" } else { "calls" }
        ));
    }
}

/// Each scene's declaration, by name: where its overrun warning points.
pub fn scene_spans(parses: &[Parse]) -> Vec<(String, ldh_diag::Span)> {
    let mut out = Vec::new();
    for p in parses {
        for item in p.file().items() {
            if item.kind != ItemKind::Scene {
                continue;
            }
            if let Some(name) = item.name() {
                out.push((
                    name.text.to_owned(),
                    p.span(name.token.start, name.token.end()),
                ));
            }
        }
    }
    out
}

/// W-TICK-OVERRAN for each scene with a gated tick over the frame, on its
/// worst tick, at the scene's declaration; for a scene with none (a scene
/// byte past the layout's names, or a ROM with no scene byte), at the
/// game's declaration, else the start of its first file.
pub fn overrun_warnings(r: &Report, parses: &[Parse]) -> Vec<Diagnostic> {
    let spans = scene_spans(parses);
    let fallback = game_span(parses);
    r.overruns()
        .into_iter()
        .filter_map(|(scene, w)| {
            let at = spans
                .iter()
                .find(|(n, _)| n == scene)
                .map(|(_, s)| s.clone())
                .or_else(|| fallback.clone())?;
            Diagnostic::from_catalog(
                Code::TickOverran,
                at,
                &[
                    ("scene", scene),
                    ("tick", &w.tick.to_string()),
                    ("cost", &thousands(w.m)),
                ],
            )
            .ok()
        })
        .collect()
}

/// The game declaration's name, else the start of the first file.
fn game_span(parses: &[Parse]) -> Option<ldh_diag::Span> {
    let game = parses.iter().find_map(|p| {
        p.file()
            .items()
            .find(|i| i.kind == ItemKind::Game)
            .and_then(|i| i.name())
            .map(|n| p.span(n.token.start, n.token.end()))
    });
    game.or_else(|| parses.first().map(|p| p.span(0, 0)))
}

const DEFECT: &str = "a compiler defect: report it with the game that shows it";

/// A measurement that could not finish, as `ldh`'s own error.
pub fn harness_error(path: &str, e: MeasureError) -> CliError {
    let h = match e {
        MeasureError::TickTooLong { tick, frames } => {
            return CliError::new(
                ErrorCode::BudgetExhausted,
                format!("tick {tick} of {path} did not end within {frames} frames on the ROM"),
                "a tick that long is a hang or a runaway loop: ldh run shows the same \
                 ticks on the interpreter",
            );
        }
        MeasureError::NotReady { frames } => {
            return CliError::new(
                ErrorCode::BudgetExhausted,
                format!("the ROM of {path} did not become ready within {frames} frames"),
                DEFECT,
            );
        }
        MeasureError::Harness(h) => h,
    };
    match h {
        HarnessError::Gbcli { ref error, .. } => gbcli_refusal(path, error, &h),
        HarnessError::Layout(why) => CliError::new(
            ErrorCode::BuildFailed,
            format!("the ROM of {path} cannot be measured: {why}"),
            DEFECT,
        ),
        HarnessError::Missing { .. } | HarnessError::ProtocolMismatch { .. } => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("ldh measure runs the ROM in gbcli: {h}"),
            format!(
                "{}; LDH_GBCLI names the binary, else gbcli on PATH",
                h.remedy()
            ),
        ),
        // Only the oracle's boundary runs make one; ldh measure's own runs
        // answer a long tick as `MeasureError::TickTooLong`.
        HarnessError::TickTooLong { tick, frames, .. } => CliError::new(
            ErrorCode::BudgetExhausted,
            format!("tick {tick} of {path} took more than {frames} frames on the ROM"),
            h.remedy(),
        ),
        HarnessError::Pipe(_) => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("ldh measure runs the ROM in gbcli: {h}"),
            h.remedy(),
        ),
    }
}

/// gbcli's refusal of a request, as the `ldh` error of its kind, gbcli's
/// code and message kept (07: never rewritten): the game's (a run that
/// never ended), the ROM's (one gbcli cannot load or read as the layout
/// says: a compiler defect), the machine's, or gbcli's own fault in the
/// session `ldh measure` keeps to itself.
fn gbcli_refusal(path: &str, error: &ErrorBody, h: &HarnessError) -> CliError {
    use gbcli_protocol::ErrorCode as G;
    let ran = format!("ldh measure ran the ROM of {path} in gbcli: {h}");
    match error.code {
        G::WallGuard => CliError::new(
            ErrorCode::WallGuard,
            error.message.clone(),
            error.remedy.clone(),
        ),
        G::BudgetExhausted => CliError::new(ErrorCode::BudgetExhausted, ran, error.remedy.clone()),
        // The CPU locked up (an illegal opcode, or a HALT or STOP nothing
        // wakes): the run never ends, and the code is the compiler's.
        G::TargetNotReached => CliError::new(ErrorCode::BudgetExhausted, ran, DEFECT),
        G::Unsupported => CliError::new(ErrorCode::Unsupported, ran, error.remedy.clone()),
        G::IoFailed => CliError::new(ErrorCode::IoFailed, ran, error.remedy.clone()),
        G::ToolchainMissing | G::BootRomMissing => {
            CliError::new(ErrorCode::ToolchainMissing, ran, error.remedy.clone())
        }
        G::BuildFailed
        | G::RomUnreadable
        | G::SymbolsUnreadable
        | G::UnknownSymbol
        | G::AmbiguousSymbol
        | G::BadAddress
        | G::BadExpression
        | G::BadRequest
        | G::Refused => CliError::new(
            ErrorCode::BuildFailed,
            format!("the ROM of {path} cannot be measured: {h}"),
            DEFECT,
        ),
        G::PredicateFalse
        | G::FrameNotNormal
        | G::Interrupted
        | G::RevMismatch
        | G::SessionBusy
        | G::RomChanged
        | G::UninitializedRead
        | G::CheckpointUnreadable
        | G::CheckpointMismatch
        | G::SessionUnreadable
        | G::SongUnreadable
        | G::PixelsUnreadable
        | G::FontUnreadable
        | G::NoSession
        | G::Internal => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("gbcli failed while ldh measure ran the ROM of {path}: {h}"),
            format!(
                "{}; run it again, and if it recurs, report it to gbcli",
                error.remedy
            ),
        ),
    }
}
