//! `ldh run` and `ldh trace`: a game played on the interpreter for some
//! logic ticks (07 ▸ Verbs), and what each prints. The run is
//! ldh-interp's ([`ldh_interp::drive`]), and so is what its end answers
//! ([`ldh_interp::run_verdict`]); this module reads the flags' files,
//! keeps the wall guard's clock, maps the verdict to an exit, and renders.

use std::fs;

use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{DEFAULT_LOGIC_TICKS, Interp, RunError, RunOptions, STEPS_PER_TICK, Verdict};
use ldh_ir::{Input, TraceRecord};
use serde::Serialize;

use crate::Output;
use crate::args::PlayArgs;
use crate::envelope;
use crate::error::CliError;
use crate::game::{self, Guarded, WallGuard};

/// A debug check that stopped a run.
#[derive(Serialize)]
struct Stop {
    tick: u32,
    check: &'static str,
    message: String,
}

/// What a run did, before it is rendered.
struct Played {
    target: &'static str,
    logic_ticks: u32,
    ran: u32,
    scene: String,
    stopped: Option<Stop>,
    records: Vec<TraceRecord>,
    last: TraceRecord,
    unapplied: Vec<String>,
    /// The verdict's exit: 0, or 1 for a debug check without
    /// `--allow-debug`.
    exit: ExitCode,
}

fn play(a: &PlayArgs, record_each: bool) -> Result<Played, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let game = game::load(path, a.target)?;
    let events = game::keys(&a.keys, a.keys_file.as_deref())?;
    let checked = ldh_check::check(&game.parses);
    let logic_ticks = a.logic_ticks.unwrap_or(DEFAULT_LOGIC_TICKS);
    let keys = ldh_interp::key_changes(&events, logic_ticks);
    let options = RunOptions {
        scene: a.scene.clone(),
        rand_seed: a.rand_seed,
        step_budget: a.step_budget.unwrap_or(STEPS_PER_TICK),
    };
    let mut interp = Interp::start(&checked, &options).map_err(|e| game::run_error(&e))?;
    let input = Input {
        ticks: logic_ticks,
        keys: keys.changes,
        pokes: Vec::new(),
    };
    let guard = WallGuard::new(a.wall_guard);
    let mut records = Vec::new();
    let end = ldh_interp::drive(&mut interp, &input, &mut |i| {
        if record_each {
            records.push(i.record());
        }
        guard.control()
    });
    let exit = match ldh_interp::run_verdict(&end, a.allow_debug) {
        Ok(Verdict::Holds) => ExitCode::Success,
        Ok(Verdict::No) => ExitCode::No,
        Ok(Verdict::StepBudget { error, .. }) => return Err(game::run_error(error)),
        Ok(Verdict::WallGuard { ticks, .. }) => {
            return Err(guard.error(Guarded::Run { logic_ticks }, ticks));
        }
        Err(e) => return Err(game::run_error(e)),
    };
    let stopped = match end {
        Err(RunError::Debug { tick, check }) => Some(Stop {
            tick,
            check: check.name(),
            message: check.to_string(),
        }),
        _ => None,
    };
    Ok(Played {
        target: game.target.name(),
        logic_ticks,
        ran: interp.ticks(),
        scene: interp.scene().to_owned(),
        stopped,
        records,
        last: interp.record(),
        unapplied: keys.unapplied.iter().map(|e| e.to_string()).collect(),
        exit,
    })
}

/// The CLI's warning for key events no tick reads.
fn unapplied_warning(p: &Played) -> Vec<String> {
    if p.unapplied.is_empty() {
        return Vec::new();
    }
    vec![format!(
        "not applied, at or past tick {}: {}",
        p.logic_ticks,
        p.unapplied.join(" ")
    )]
}

fn unapplied_line(p: &Played) -> Option<String> {
    unapplied_warning(p)
        .first()
        .map(|w| format!("warning: {w}\n"))
}

/// The trace's records, one JSON line each.
fn lines(records: &[TraceRecord]) -> String {
    records
        .iter()
        .map(|r| format!("{}\n", r.to_json_line()))
        .collect()
}

#[derive(Serialize)]
struct TraceFile<'a> {
    file: &'a str,
    records: usize,
}

#[derive(Serialize)]
struct RunResult<'a> {
    target: &'a str,
    logic_ticks: u32,
    ran: u32,
    scene: &'a str,
    stopped: &'a Option<Stop>,
    trace: Option<TraceFile<'a>>,
    state: Option<&'a TraceRecord>,
    unapplied_keys: &'a [String],
}

/// `ldh run`.
pub fn run_verb(a: &PlayArgs) -> Result<Output, CliError> {
    let p = play(a, a.trace.is_some())?;
    if let Some(file) = &a.trace {
        fs::write(file, lines(&p.records)).map_err(|e| {
            CliError::new(
                ErrorCode::IoFailed,
                format!("cannot write the trace to `{file}`: {e}"),
                "check that the folder exists and can be written",
            )
        })?;
    }
    let trace = a.trace.as_deref().map(|file| TraceFile {
        file,
        records: p.records.len(),
    });
    let stdout = if a.json {
        envelope::ok_warning(
            &RunResult {
                target: p.target,
                logic_ticks: p.logic_ticks,
                ran: p.ran,
                scene: &p.scene,
                stopped: &p.stopped,
                trace,
                state: a.state.then_some(&p.last),
                unapplied_keys: &p.unapplied,
            },
            &unapplied_warning(&p),
        )
    } else {
        let mut out = format!(
            "ran {} of {} logic ticks; scene {}\n",
            p.ran, p.logic_ticks, p.scene
        );
        if let Some(s) = &p.stopped {
            out.push_str(&format!("debug check in tick {}: {}\n", s.tick, s.message));
        }
        if let Some(t) = trace {
            out.push_str(&format!("trace {}: {} records\n", t.file, t.records));
        }
        if a.state {
            out.push_str(&state_rows(&p.last));
        }
        out
    };
    // The CLI's warning goes where `ldh trace` puts it: stderr, or the
    // envelope's warnings with --json.
    let stderr = if a.json {
        String::new()
    } else {
        unapplied_line(&p).unwrap_or_default()
    };
    Ok(Output {
        stdout,
        stderr,
        exit: p.exit,
    })
}

#[derive(Serialize)]
struct TraceResult<'a> {
    target: &'a str,
    logic_ticks: u32,
    records: &'a [TraceRecord],
    stopped: &'a Option<Stop>,
    unapplied_keys: &'a [String],
}

/// `ldh trace`: the records on stdout; a debug check that ended them, and
/// any key event never applied, on stderr.
pub fn trace_verb(a: &PlayArgs) -> Result<Output, CliError> {
    let p = play(a, true)?;
    if a.json {
        let stdout = envelope::ok_warning(
            &TraceResult {
                target: p.target,
                logic_ticks: p.logic_ticks,
                records: &p.records,
                stopped: &p.stopped,
                unapplied_keys: &p.unapplied,
            },
            &unapplied_warning(&p),
        );
        return Ok(Output {
            stdout,
            stderr: String::new(),
            exit: p.exit,
        });
    }
    let mut stderr: String = unapplied_line(&p).unwrap_or_default();
    if let Some(s) = &p.stopped {
        let e = CliError::new(
            ErrorCode::DebugCheck,
            format!("a debug check fired in tick {}: {}", s.tick, s.message),
            "the records above are the ticks before it; pass --allow-debug to exit 0",
        );
        stderr.push_str(&e.text());
    }
    Ok(Output {
        stdout: lines(&p.records),
        stderr,
        exit: p.exit,
    })
}

/// The compared state as rows, `path value`, each path one a trace names
/// (and `set` writes): the tick, the scene, the camera, then vars, scene
/// fields, pools and streams by name, then each live actor's fields in
/// spawn order. Values are raw, as the trace's.
pub fn state_rows(r: &TraceRecord) -> String {
    let mut out = format!(
        "tick {}\nscene {}\ncamera.x {}\ncamera.y {}\n",
        r.tick, r.scene, r.camera.x, r.camera.y
    );
    let maps: [(&str, Vec<(&String, i64)>); 4] = [
        ("vars", r.vars.iter().map(|(k, v)| (k, *v)).collect()),
        (
            "scene_fields",
            r.scene_fields.iter().map(|(k, v)| (k, *v)).collect(),
        ),
        (
            "pools",
            r.pools.iter().map(|(k, v)| (k, i64::from(*v))).collect(),
        ),
        (
            "rng",
            r.rng.iter().map(|(k, v)| (k, i64::from(*v))).collect(),
        ),
    ];
    for (head, rows) in maps {
        for (k, v) in rows {
            out.push_str(&format!("{head}.{k} {v}\n"));
        }
    }
    for a in &r.actors {
        for (k, v) in &a.fields {
            out.push_str(&format!("actors.{}[{}].{k} {v}\n", a.kind, a.slot));
        }
    }
    out
}
