//! A game's files made a started run, as `ldh play` makes one from a folder
//! (crates/ldh/src/live.rs and shot.rs), but with the art converted by the
//! pure converter and every file read from the in-memory map. The steps
//! are the native ones in the native order, so a frame here is the frame
//! `ldh run --shot` shows (held by crates/ldh/tests/it/web_parity.rs).

use std::fmt::Write as _;
use std::path::Path;

use gbcli_protocol::ImageKind;
use ldh_check::{CheckOptions, Checked, SourceFile, parse_game, source_files};
use ldh_diag::{Diagnostic, Severity};
use ldh_interp::{Art, Interp, Placement, RunOptions, STEPS_PER_TICK};
use ldh_ir::ast::Program;
use ldh_ir::lir::SongArt;
use ldh_player::{DEFAULT_SAMPLE_RATE, Live, Player};

use crate::files::Files;

/// The game's own folder is the root of the map.
const ROOT: &str = ".";

/// What stopped a game from starting, as text for the page.
pub struct Refusal {
    /// Check diagnostics, one per line; empty when the game never got to
    /// the checker.
    pub diagnostics: String,
    /// The plain reason, for a refusal that is not a diagnostic.
    pub error: String,
}

impl Refusal {
    fn error(error: String) -> Self {
        Refusal {
            diagnostics: String::new(),
            error,
        }
    }
}

/// The sources the map holds, as `ldh check` reads a folder.
fn sources(files: &mut Files) -> Result<Vec<SourceFile>, Refusal> {
    let names = source_files(ROOT, ldh_check::DirId(String::new()), files).map_err(|e| {
        Refusal::error(match e {
            ldh_check::ListError::NoSources { .. } => {
                "no .ldh file in the chosen files: pick the game's folder".to_owned()
            }
            other => format!("cannot list the game's files: {other:?}"),
        })
    })?;
    names
        .into_iter()
        .map(|name| {
            let bytes = files.get(&name).unwrap_or_default().to_vec();
            let text = String::from_utf8(bytes)
                .map_err(|_| Refusal::error(format!("{name} is not UTF-8 text")))?;
            Ok(SourceFile { name, text })
        })
        .collect()
}

/// The diagnostics as the page lists them: place, severity, code, message,
/// and the remedy under it.
pub fn render(diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diagnostics {
        let severity = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Lint => "lint",
        };
        let p = &d.primary;
        let _ = writeln!(
            out,
            "{}:{}:{}: {severity} {}: {}",
            p.file,
            p.line,
            p.col,
            d.code.name(),
            d.message
        );
        if let Some(remedy) = &d.remedy {
            let _ = writeln!(out, "    {remedy}");
        }
    }
    out
}

/// The art and the songs of `typed`, converted by ldh-art from the map's
/// files: the songs as the packed blobs the player reads, in declaration
/// order, with no gbcli.
fn art(typed: &Program, files: &Files) -> Result<(Art, Vec<SongArt>), Refusal> {
    let plan = ldh_plan::plan(typed, Path::new(""));
    if plan.is_empty() && plan.songs.is_empty() {
        return Ok((Art::default(), Vec::new()));
    }
    let request = ldh_plan::request(&plan, |file| {
        files
            .get(file)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "not among the chosen files".to_owned())
    })
    .map_err(|e| Refusal::error(format!("cannot convert the game's art: {e}")))?;
    let art = ldh_art::convert(&request)
        .map_err(|e| Refusal::error(format!("cannot convert the game's art: {e}")))?;
    let songs = ldh_art::convert_songs(&request.songs)
        .map_err(|e| Refusal::error(format!("cannot convert the game's songs: {e}")))?;
    Ok((art, songs))
}

/// The interpreter's placement for a game converted from `art`, as
/// `shot::placement_for` makes it for a run that has its art in hand
/// (fonts are left out: a game with a font is refused before this).
fn placement(checked: &Checked<'_>, typed: &Program, art: &Art) -> Result<Placement, Refusal> {
    let parts = ldh_assets::parts::parts(typed, art)
        .map_err(|e| Refusal::error(format!("cannot compose a parted sprite: {e:?}")))?;
    let mut p = Placement {
        holds: ldh_lower::holds(checked).unwrap_or_default(),
        ..Placement::default()
    };
    for composed in parts {
        if let Some(a) = typed.assets.iter().find(|a| a.name == composed.name) {
            for (i, part) in a.parts.iter().enumerate() {
                p.part_tiles
                    .insert((a.name.clone(), part.name.clone()), composed.part_tiles(i));
            }
        }
        p.parts.insert(composed.name.clone(), composed);
    }
    p.sheets = art
        .images
        .iter()
        .filter(|(_, i)| i.asset.kind == ImageKind::Sprites)
        .map(|(name, i)| (name.clone(), i.clone()))
        .collect();
    Ok(p)
}

/// What a start gives back.
pub struct Started {
    pub live: Live<'static>,
    pub diagnostics: String,
    /// The game's songs in declaration order, each with the packed blob the
    /// live player plays it from.
    pub songs: Vec<SongArt>,
}

/// Checks the game in `files` and starts it.
///
/// The interpreter borrows its checked program, so the program is leaked
/// for the run: `Box::leak` gives it the `'static` life the borrow needs.
/// That is a one-time cost of a few hundred KiB a load and is never
/// reclaimed within an instance; the page makes a fresh wasm instance for
/// each game it loads, so the whole heap goes with the old instance.
pub fn start(files: &mut Files) -> Result<Started, Refusal> {
    let sources = sources(files)?;
    let options = CheckOptions {
        target: None,
        deny_warnings: false,
    };
    let parsed = parse_game(&sources, &options)
        .map_err(|e| Refusal::error(format!("cannot settle the target: {e:?}")))?;
    let parsed: &'static _ = Box::leak(Box::new(parsed));
    let check = parsed.check();
    let diagnostics = render(&check.report.diagnostics);
    let has_errors = check
        .report
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error);
    if has_errors {
        return Err(Refusal {
            diagnostics,
            error: "the game does not check, so it does not run".to_owned(),
        });
    }
    let Some(checked) = check.checked else {
        return Err(Refusal::error("the game has no checked program".to_owned()));
    };
    let checked: &'static Checked<'static> = Box::leak(Box::new(checked));
    let refuse = |r: Refusal| Refusal {
        diagnostics: diagnostics.clone(),
        error: r.error,
    };
    let typed = checked.runnable();
    let (art, songs) = match typed {
        Some(t) => art(t, files).map_err(refuse)?,
        None => (Art::default(), Vec::new()),
    };
    let placement = match typed {
        Some(t) => placement(checked, t, &art).map_err(refuse)?,
        None => Placement::default(),
    };
    let run = RunOptions {
        scene: None,
        rand_seed: None,
        step_budget: STEPS_PER_TICK,
        battery: None,
        save_glyphs: typed.map(ldh_ir::sav::save_glyphs),
        arrays: false,
    };
    let mut interp = Interp::start(checked, &run).map_err(|e| Refusal {
        diagnostics: diagnostics.clone(),
        error: format!("the game stops at power-on: {e}"),
    })?;
    interp.set_placement(placement);
    Ok(Started {
        // Sound is on from the first tick, at the default rate, so that a
        // page that learns its device's rate later can still replay to it.
        live: Live::new(Player::new(interp, art))
            .with_audio(DEFAULT_SAMPLE_RATE)
            .with_songs(&songs),
        diagnostics,
        songs,
    })
}
