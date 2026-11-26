//! `ldh run --on rom --shot FILE` (07 Revision 1870): the game built as
//! `ldh measure` builds it into a folder of its own, played in gbcli for
//! `--logic-ticks` ticks under the key script (`@N` counts logic ticks,
//! as everywhere), and the screen the ROM shows written as a PNG. It is
//! the one way to look at a canvas, which the interpreter's `--shot`
//! draws blank. The ticks and the build are `measure`'s; this module asks
//! gbcli for the shot where the last tick ended and copies it out.

use gbcli_protocol::{Op, RunArgs, ShotArgs, ShotReadArgs};
use ldh_gbcli::measure::{MeasureError, Probe, Script, measure_ticks};
use ldh_gbcli::{HarnessError, Serve};
use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::DEFAULT_LOGIC_TICKS;
use ldh_ir::Input;
use serde::Serialize;

use crate::args::PlayArgs;
use crate::error::CliError;
use crate::measure::{Work, harness_error};

use crate::{Output, build, envelope, game};

/// The PNG's scale: 1, so it is the 160 by 144 screen, as the
/// interpreter's shot is.
const SCALE: u32 = 1;

/// A ROM shot written. `pixels` is gbcli's fingerprint of the screen: two
/// shots of one picture share it, whatever else their PNGs differ in, so
/// a script (or a test) can tell whether a key changed the screen.
#[derive(Serialize)]
struct RomShotFile {
    file: String,
    width: u32,
    height: u32,
    pixels: String,
}

#[derive(Serialize)]
struct RomShot<'a> {
    target: &'a str,
    on: &'static str,
    logic_ticks: u32,
    shot: RomShotFile,
    unapplied_keys: &'a [String],
}

/// `ldh run --on rom`; the parser has seen to `--shot` and refused the
/// flags a ROM cannot take.
pub fn run_on_rom(a: &PlayArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let file = a.shot.as_deref().expect("--on rom needs --shot, parsed");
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
    let layout = build::build_into(path, &g, &checked, &rom, &ldh_opt::Passes::default())?.layout;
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
    let mut serve = Serve::start(&build::gbcli(), &work.0, Some(("shot", &rom)))
        .map_err(|e| harness_error(path, MeasureError::Harness(e)))?;
    serve.set_wall_guard(a.wall_guard);
    measure_ticks(&mut serve, &probe, &script).map_err(|e| harness_error(path, e))?;
    let made = shot(&mut serve, &work).map_err(|e| harness_error(path, e))?;
    drop(serve);
    std::fs::copy(work.0.join("shot.png"), file).map_err(|e| {
        CliError::new(
            ErrorCode::IoFailed,
            format!("cannot write the shot to `{file}`: {e}"),
            "check that the folder exists and can be written",
        )
    })?;
    let shot = RomShotFile {
        file: file.to_owned(),
        width: made.width,
        height: made.height,
        pixels: made.pixels,
    };
    let unapplied: Vec<String> = keys.unapplied.iter().map(|e| e.to_string()).collect();
    let mut stderr = String::new();
    let mut warnings = Vec::new();
    if !unapplied.is_empty() {
        let w = format!(
            "not applied, at or past tick {logic_ticks}: {}",
            unapplied.join(" ")
        );
        stderr = format!("warning: {w}\n");
        warnings.push(w);
    }
    if a.json {
        let result = RomShot {
            target: g.target.name(),
            on: "rom",
            logic_ticks,
            shot,
            unapplied_keys: &unapplied,
        };
        return Ok(Output {
            stdout: envelope::ok_warning(&result, &warnings),
            stderr: String::new(),
            exit: ExitCode::Success,
        });
    }
    Ok(Output {
        stdout: format!(
            "ran {logic_ticks} logic ticks on the ROM\nshot {}: {}x{}, pixels {}\n",
            shot.file, shot.width, shot.height, shot.pixels
        ),
        stderr,
        exit: ExitCode::Success,
    })
}

/// The screen the last tick shows, written to
/// `shot.png` in gbcli's folder.
fn shot(serve: &mut Serve, work: &Work) -> Result<gbcli_protocol::ShotMade, MeasureError> {
    // A tick's drawing reaches the display in the next frame's vblank, so
    // the last complete frame at the stop is the tick before's. One frame
    // more shows the last tick's own (measured: a fill pressed at tick 3
    // showed a tick sooner with it).
    serve
        .call(Op::Run(RunArgs {
            frames: Some(1),
            ..RunArgs::default()
        }))
        .map_err(MeasureError::Harness)?;
    let made = serve
        .call(Op::Shot(ShotReadArgs {
            shot: ShotArgs {
                path: work.0.join("shot.png").display().to_string(),
                scale: Some(SCALE),
                any_frame: true,
                ..ShotArgs::default()
            },
            since: None,
        }))
        .map_err(MeasureError::Harness)?;
    let made = made.shot.ok_or_else(|| {
        MeasureError::Harness(HarnessError::Pipe("gbcli's shot answered no shot".into()))
    })?;
    Ok(made)
}
