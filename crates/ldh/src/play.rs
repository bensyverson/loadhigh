//! `ldh run` and `ldh trace`: a game played on the interpreter for some
//! logic ticks (07 ▸ Verbs), and what each prints. The run is
//! ldh-interp's ([`ldh_interp::play`]), and so is what its end answers
//! ([`ldh_interp::Session::verdict`]); this module reads the flags' files,
//! keeps the wall guard's clock, maps the verdict to an exit, and renders.

use std::fs;

use ldh_diag::text::{Color, render};
use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{DEFAULT_LOGIC_TICKS, RunError, RunOptions, STEPS_PER_TICK, Verdict};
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
    /// Power-on stopped the run, before any tick.
    at_power_on: bool,
    records: Vec<TraceRecord>,
    /// The compared state at the end; None when power-on stopped it.
    last: Option<TraceRecord>,
    unapplied: Vec<String>,
    /// The run's warnings (ldh-interp's `Session::warnings`), each in
    /// ldh-diag's text form without its last newline: `ldh run` prints
    /// them, `ldh trace` leaves them out (question 520 (e)).
    run_warnings: Vec<String>,
    /// `run --shot`'s frame, after a run that ran every tick.
    frame: Option<ldh_interp::Framebuffer>,
    /// The verdict's exit (0, or 1 for a debug check without
    /// `--allow-debug`), or the exit-3 or exit-5 error the run ended
    /// with, which keeps what ran beside it (review rv75b).
    end: Result<ExitCode, CliError>,
}

fn play(a: &PlayArgs, record_each: bool) -> Result<Played, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let game = game::load(path, a.target)?;
    let checked = game::check(path, &game)?;
    // Converted before the run, so a gbcli that is missing or refuses the
    // art stops it before any tick; the plan reads the typed AST.
    let art = match &a.shot {
        Some(_) => Some(crate::shot::art(path, &checked)?),
        None => None,
    };
    // A parted sprite's frames draw from its composed art, and its part
    // changes stream by its slots' tiles, which the placement carries
    // (questions 783 (a), 803 (a)), shot or not.
    let placement = crate::shot::placement_for(path, &checked, art.as_ref())?;
    let events = game::keys(&a.keys, a.keys_file.as_deref())?;
    let logic_ticks = a.logic_ticks.unwrap_or(DEFAULT_LOGIC_TICKS);
    let keys = ldh_interp::key_changes(&events, logic_ticks);
    let options = RunOptions {
        scene: a.scene.clone(),
        rand_seed: a.rand_seed,
        step_budget: a.step_budget.unwrap_or(STEPS_PER_TICK),
        battery: None,
        // The glyphs the game's texts show, so a restored named glyph is
        // itself and a scalar past the BMP draws itself as the ROM draws
        // it (05 ▸ Save/SRAM); the walk reads the typed AST, so `ldh run`
        // stays clear of lowering.
        save_glyphs: checked.runnable().map(ldh_ir::sav::save_glyphs),
        arrays: a.state,
    };
    let input = Input {
        ticks: logic_ticks,
        keys: keys.changes,
        pokes: Vec::new(),
    };
    // Before any tick, as a malformed key script is (D-KEYS-OPPOSING).
    ldh_interp::refuse_opposing(&input).map_err(|e| game::run_error(&e))?;
    let guard = WallGuard::new(a.wall_guard);
    let mut records = Vec::new();
    // An error before power-on ran nothing, and has nothing to keep.
    let session = ldh_interp::play_placed(&checked, &options, placement, &input, &mut |i| {
        if record_each {
            records.push(i.record());
        }
        guard.control()
    })
    .map_err(|e| game::run_error(&e))?;
    let end = match session.verdict(a.allow_debug) {
        Ok(Verdict::Holds) => Ok(ExitCode::Success),
        Ok(Verdict::No) => Ok(ExitCode::No),
        Ok(Verdict::StepBudget { error, .. }) => Err(game::run_error(error)),
        // A test's verdict; a run's end never gives it.
        Ok(Verdict::BadKeys { error, .. }) => Err(game::run_error(error)),
        Ok(Verdict::WallGuard { ticks, .. }) => {
            Err(guard.error(Guarded::Run { logic_ticks }, ticks))
        }
        Err(e) => Err(game::run_error(e)),
    };
    let stopped = match &session.end {
        Err(RunError::Debug { tick, check }) => Some(Stop {
            tick: *tick,
            check: check.name(),
            message: check.to_string(),
        }),
        _ => None,
    };
    let frame = match (&art, &session.interp, &session.end) {
        (Some(art), Some(interp), Ok(_)) => Some(interp.frame(art)),
        _ => None,
    };
    Ok(Played {
        frame,
        target: game.target.name(),
        logic_ticks,
        ran: session.ticks(),
        scene: session.scene().to_owned(),
        stopped,
        at_power_on: session.interp.is_none(),
        records,
        last: session.record().cloned(),
        unapplied: keys.unapplied.iter().map(|e| e.to_string()).collect(),
        run_warnings: session
            .warnings()
            .iter()
            .map(|d| render(d, Color::Never).trim_end().to_owned())
            .collect(),
        end,
    })
}

/// What a verb prints once its result is rendered: the result alone, or
/// beside the error the run ended with (an exit 3 or 5: cli-design ▸
/// Exit codes, "last state attached", as `ldh test`'s exit 3), the
/// error's two lines after `stderr`.
fn finish(
    json: bool,
    result: &impl Serialize,
    warnings: &[String],
    text: String,
    mut stderr: String,
    end: &Result<ExitCode, CliError>,
) -> Output {
    let stdout = match (end, json) {
        (Ok(_), true) => envelope::ok_warning(result, warnings),
        (Err(e), true) => envelope::error_with(e, result, warnings),
        (_, false) => text,
    };
    let exit = match end {
        Ok(exit) => *exit,
        Err(e) => {
            stderr.push_str(&e.text());
            e.exit_code()
        }
    };
    Output {
        stdout,
        stderr,
        exit,
    }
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
    shot: Option<crate::shot::ShotFile>,
    state: Option<&'a TraceRecord>,
    unapplied_keys: &'a [String],
}

/// `ldh run`.
pub fn run_verb(a: &PlayArgs) -> Result<Output, CliError> {
    let p = play(a, a.trace.is_some())?;
    let mut end = p.end.clone();
    let mut warnings = unapplied_warning(&p);
    let mut trace = None;
    if let Some(file) = &a.trace {
        match fs::write(file, lines(&p.records)) {
            Ok(()) => {
                trace = Some(TraceFile {
                    file,
                    records: p.records.len(),
                });
            }
            // A run that otherwise exits 0 ends with the file it could not
            // write (07 Revision 34); any other end is the run's own, and
            // the file is a warning beside it.
            Err(e) if matches!(end, Ok(ExitCode::Success)) => {
                end = Err(CliError::new(
                    ErrorCode::IoFailed,
                    format!("cannot write the trace to `{file}`: {e}"),
                    "check that the folder exists and can be written",
                ));
            }
            Err(e) => warnings.push(format!(
                "cannot write the trace to `{file}` ({}): {e}",
                ErrorCode::IoFailed.name()
            )),
        }
    }
    let shot = write_shot(a, &p, &mut end, &mut warnings);
    let state = if a.state { p.last.as_ref() } else { None };
    let mut text = format!(
        "ran {} of {} logic ticks; scene {}\n",
        p.ran, p.logic_ticks, p.scene
    );
    if let Some(s) = &p.stopped {
        if p.at_power_on {
            text.push_str(&format!("debug check at power-on: {}\n", s.message));
        } else {
            text.push_str(&format!("debug check in tick {}: {}\n", s.tick, s.message));
        }
    }
    if let Some(t) = &trace {
        text.push_str(&format!("trace {}: {} records\n", t.file, t.records));
    }
    if let Some(s) = &shot {
        text.push_str(&format!("shot {}: {}x{}\n", s.file, s.width, s.height));
    }
    if let Some(last) = state {
        text.push_str(&state_rows(last));
    }
    // The run's warnings, then the CLI's, which go where `ldh trace` puts
    // them: stderr, or the envelope's warnings with --json. A run's
    // warning is a diagnostic, printed as `ldh check` prints one.
    let mut stderr = String::new();
    if !a.json {
        stderr.extend(p.run_warnings.iter().map(|w| format!("{w}\n")));
        stderr.extend(warnings.iter().map(|w| format!("warning: {w}\n")));
    }
    warnings.splice(0..0, p.run_warnings.iter().cloned());
    let result = RunResult {
        target: p.target,
        logic_ticks: p.logic_ticks,
        ran: p.ran,
        scene: &p.scene,
        stopped: &p.stopped,
        trace,
        shot,
        state,
        unapplied_keys: &p.unapplied,
    };
    Ok(finish(a.json, &result, &warnings, text, stderr, &end))
}

/// `--shot FILE`: the frame after the last tick as a PNG. A run that
/// stopped before it has no whole frame to show, and says so; a file that
/// cannot be written is the trace file's case (07 Revision 34).
fn write_shot(
    a: &PlayArgs,
    p: &Played,
    end: &mut Result<ExitCode, CliError>,
    warnings: &mut Vec<String>,
) -> Option<crate::shot::ShotFile> {
    let file = a.shot.as_ref()?;
    let Some(f) = &p.frame else {
        warnings.push(format!(
            "no shot written to `{file}`: the run stopped before its last tick"
        ));
        return None;
    };
    if !f.missing_glyphs.is_empty() {
        let chars: String = f.missing_glyphs.iter().collect();
        warnings.push(format!(
            "the shot draws {chars:?} blank: the game's font has no glyph for them \
             (the built-in font draws ASCII and the say and menu marks)"
        ));
    }
    match fs::write(file, {
        let (w, h, shades) =
            crate::shot::scaled(f.width, f.height, &f.shades, a.shot_scale.unwrap_or(1));
        ldh_assets::png::encode(w, h, &shades)
    }) {
        Ok(()) => Some(crate::shot::ShotFile {
            file: file.clone(),
            width: f.width.saturating_mul(a.shot_scale.unwrap_or(1) as u16),
            height: f.height.saturating_mul(a.shot_scale.unwrap_or(1) as u16),
        }),
        Err(e) if matches!(end, Ok(ExitCode::Success)) => {
            *end = Err(CliError::new(
                ErrorCode::IoFailed,
                format!("cannot write the shot to `{file}`: {e}"),
                "check that the folder exists and can be written",
            ));
            None
        }
        Err(e) => {
            warnings.push(format!(
                "cannot write the shot to `{file}` ({}): {e}",
                ErrorCode::IoFailed.name()
            ));
            None
        }
    }
}

#[derive(Serialize)]
struct TraceResult<'a> {
    target: &'a str,
    logic_ticks: u32,
    records: &'a [TraceRecord],
    stopped: &'a Option<Stop>,
    unapplied_keys: &'a [String],
}

/// `ldh trace`: the records on stdout; a debug check or an error that
/// ended them, and any key event never applied, on stderr.
pub fn trace_verb(a: &PlayArgs) -> Result<Output, CliError> {
    let p = play(a, true)?;
    let mut stderr = String::new();
    if !a.json {
        stderr.push_str(&unapplied_line(&p).unwrap_or_default());
        if let Some(s) = &p.stopped {
            stderr.push_str(&debug_stop(s, p.at_power_on).text());
        }
    }
    let result = TraceResult {
        target: p.target,
        logic_ticks: p.logic_ticks,
        records: &p.records,
        stopped: &p.stopped,
        unapplied_keys: &p.unapplied,
    };
    Ok(finish(
        a.json,
        &result,
        &unapplied_warning(&p),
        lines(&p.records),
        stderr,
        &p.end,
    ))
}

/// The lines a debug check that ended a trace prints on stderr, whatever
/// the exit `--allow-debug` gives it.
fn debug_stop(s: &Stop, at_power_on: bool) -> CliError {
    if at_power_on {
        CliError::new(
            ErrorCode::DebugCheck,
            format!("a debug check fired at power-on: {}", s.message),
            "no tick ran; fix what the check names, or pass --allow-debug to exit 0",
        )
    } else {
        CliError::new(
            ErrorCode::DebugCheck,
            format!("a debug check fired in tick {}: {}", s.tick, s.message),
            "the records above are the ticks before it; pass --allow-debug to exit 0",
        )
    }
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
