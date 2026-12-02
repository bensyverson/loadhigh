//! `ldh build [PATH] [--out FILE.gb] [--target T] [--json] [--]` (07 ▸
//! Verbs, the Act row): the game checked, lowered by ldh-lower, emitted by
//! ldh-gb and built by gbcli's `build` op (ldh-gbcli), writing the ROM, the
//! `.sym` beside it as gbcli's `--out FILE` does, and the layout map the
//! oracle reads, `FILE.layout.json`; a build that fails leaves none of
//! them, an earlier build's removed first. A link error names a section, which
//! ldh-gb names `file:line:owner`, so it is reported at that `.ldh` line.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ldh_check::Checked;
use ldh_gbcli::{BuildError, HarnessError};
use ldh_help::{ErrorCode, ExitCode, Verb};
use ldh_ir::Layout;
use serde::Serialize;

use crate::args::UsageError;
use crate::error::CliError;
use crate::{Output, envelope, game, shade_listing};

/// `ldh build`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildArgs {
    pub path: Option<String>,
    pub out: Option<String>,
    pub target: Option<ldh_target::Target>,
    /// The optimization passes run between lowering and emission.
    pub passes: ldh_opt::Passes,
    pub json: bool,
}

pub fn parse(rest: &[String]) -> Result<BuildArgs, UsageError> {
    let mut out = BuildArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    let value = |args: &mut std::slice::Iter<'_, String>, flag: &str| {
        args.next()
            .cloned()
            .ok_or_else(|| UsageError::MissingValue {
                verb: Verb::Build,
                flag: flag.to_owned(),
            })
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            _ if flags_end || !arg.starts_with('-') || arg == "-" => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Build,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            "--out" => out.out = Some(value(&mut args, "--out")?),
            "--target" => {
                let given = value(&mut args, "--target")?;
                out.target = Some(
                    given
                        .parse()
                        .map_err(|_| UsageError::UnknownTarget { given })?,
                );
            }
            crate::args::PASSES => {
                out.passes = crate::args::passes(&value(&mut args, crate::args::PASSES)?)?;
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Build,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct Built<'a> {
    target: &'a str,
    rom: String,
    sym: String,
    layout: String,
    /// Every color the project's shading decided that a `shade` pin can
    /// move in the ROM (the shade table ▸ 4): the art's, and each hex
    /// entry of a palette some `bg.pal` write names, pinned colors marked,
    /// so an agent can always read the shades its ROM draws.
    shades: Vec<crate::shade_listing::ShadeRow>,
    /// Each scene's tiles, where the tilesets are scoped to scenes (06 ▸
    /// Memory layout ▸ Tile slots by scene).
    #[serde(skip_serializing_if = "Option::is_none")]
    tiles: Option<crate::budget_tiles::TileBudget>,
}

/// The gbcli `ldh` runs: `LDH_GBCLI`, else `gbcli` on PATH. Its one lookup:
/// the build, the art conversion, `--shot`, `measure` and `test --on rom`
/// all take it from here.
pub fn gbcli() -> PathBuf {
    std::env::var_os("LDH_GBCLI").map_or_else(|| PathBuf::from("gbcli"), PathBuf::from)
}

/// The ROM's default path: `build/<name>.gb` in the game's folder, the name
/// the folder's own, or a single file's stem.
fn default_out(path: &str) -> PathBuf {
    let p = Path::new(path);
    let name = if p.is_dir() {
        // The folder as PATH spells it, a link by its own name; a PATH
        // ending in `..` spells none, so the filesystem is asked.
        std::path::absolute(p)
            .ok()
            .filter(|a| a.file_name().is_some())
            .or_else(|| p.canonicalize().ok())
            .and_then(|a| a.file_name().map(|n| n.to_string_lossy().into_owned()))
    } else {
        p.file_stem().map(|n| n.to_string_lossy().into_owned())
    };
    let root = crate::shot::root(path);
    let root = if root == Path::new(".") {
        PathBuf::new()
    } else {
        root
    };
    root.join("build")
        .join(format!("{}.gb", name.unwrap_or_else(|| "game".to_owned())))
}

/// The game at `path`, loaded as `g` and checked as `checked`, built into
/// `rom` (absolute): the ROM,
/// the `.sym` beside it, and the layout map `ROM.layout.json`, which it
/// also returns, its LIR rewritten by `passes` before emission. `ldh
/// build` and `ldh measure` both build through it.
pub(crate) fn build_into(
    path: &str,
    g: &game::Game,
    checked: &Checked<'_>,
    rom: &Path,
    passes: &ldh_opt::Passes,
) -> Result<BuiltRom, CliError> {
    build_rom(path, g, checked, rom, passes, None)
}

/// What [`build_rom`] built: the layout map, the LIR, the assembly
/// the ROM was built from (the placed one, for a banked game), the
/// colors the conversion's shading decided, which `ldh build`'s listing
/// reads, and the art it was made from.
pub(crate) struct BuiltRom {
    pub layout: Layout,
    pub lir: ldh_ir::lir::Program,
    pub asm: String,
    pub shades: Vec<gbcli_protocol::ColorShade>,
    pub art: ldh_interp::Art,
}

/// [`build_into`], powering on in scene `start` where it names one
/// (`ldh test --on rom`'s ROM for a test `in` another scene than the
/// program's `start`), keeping the assembly too, which `ldh budget`
/// reads beside the build's `.map`.
pub(crate) fn build_rom(
    path: &str,
    g: &game::Game,
    checked: &Checked<'_>,
    rom: &Path,
    passes: &ldh_opt::Passes,
    start: Option<&str>,
) -> Result<BuiltRom, CliError> {
    remove_outputs(rom)?;
    let lowered = lower_and_emit_from(&gbcli(), path, checked, passes, start)?;
    let (lir, mut asm, sources) = (lowered.lir, lowered.asm, lowered.sources);
    if let Some(dir) = rom.parent() {
        std::fs::create_dir_all(dir).map_err(|e| io_error(dir, &e))?;
    }
    let work = scratch_dir("ldh-build");
    let mut made = ldh_gbcli::build_asm_with(&gbcli(), &work, &asm, &sources, rom);
    let mut refused = None;
    // A song bigger than a bank is its own problem on either layout, and
    // no banking places it.
    if let Some(o) = crate::build_rom0::overflow(&made)
        && let Some((song, bytes)) = ldh_gb::hugedriver::oversized_song(&lir, &o)
    {
        let _ = std::fs::remove_dir_all(&work);
        return Err(crate::build_rom0::song_too_big(song, bytes));
    }
    if let Some(o) = crate::build_rom0::overflow(&made) {
        let at = manifest_at(g, checked);
        // An MBC5 game past ROM0 and bank 1 is built banked (06 ▸
        // Banking); a `rom: 32k` one has no banks to spill into.
        let banked = if lir.cartridge.layout.has_mapper() {
            crate::build_banks::build(
                path,
                &lir,
                (&gbcli(), &sources),
                &work.join("banks"),
                rom,
                &at,
            )
        } else {
            Ok(crate::build_banks::Banked::Unmeasured)
        };
        match banked {
            Ok(crate::build_banks::Banked::Built(m, placed)) => {
                made = *m;
                asm = placed;
            }
            Ok(crate::build_banks::Banked::Overflow(e)) | Err(e) => refused = Some(e),
            Ok(crate::build_banks::Banked::Unmeasured) => {
                refused = Some(crate::build_rom0::refusal(
                    path,
                    (lir.cartridge.layout, &at),
                    &gbcli(),
                    &work.join("measure"),
                    (&asm, &sources),
                    &o,
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    if let Some(e) = refused {
        return Err(e);
    }
    made.map_err(build_error)?;
    let layout = ldh_lower::layout_map(&lir);
    let file = rom.with_extension("layout.json");
    std::fs::write(&file, layout.to_json()).map_err(|e| io_error(&file, &e))?;
    Ok(BuiltRom {
        layout,
        lir,
        asm,
        shades: lowered.shades,
        art: lowered.art,
    })
}

/// Where game `g`'s manifest stands, `file:line:col`, which a diagnostic
/// about its cartridge names; the first file's start where it has none.
fn manifest_at(g: &game::Game, checked: &Checked<'_>) -> crate::build_rom0::ManifestAt {
    let at = checked.typed.game.as_ref().and_then(|game| {
        let parse = g.parses.get(game.origin.file.0 as usize)?;
        let span = parse.span(
            game.origin.span.start as usize,
            game.origin.span.end as usize,
        );
        Some(format!("{}:{}:{}", span.file, span.line, span.col))
    });
    let first = || {
        g.parses
            .first()
            .map_or_else(String::new, |p| format!("{}:1:1", p.file_name()))
    };
    crate::build_rom0::ManifestAt(at.unwrap_or_else(first))
}

/// What [`lower_and_emit_from`] made: the LIR, its assembly, the sources
/// the build links beside it (each song's and hUGEDriver's, ldh-gb
/// hugedriver.rs; none without a `song`), and the colors the art
/// conversion's shading decided, with what decided them, which `ldh
/// build`'s listing filters to the ones a pin can move (the shade table ▸
/// 4).
pub struct Lowered {
    pub lir: ldh_ir::lir::Program,
    pub asm: String,
    pub sources: Vec<ldh_ir::lir::AsmSource>,
    pub shades: Vec<gbcli_protocol::ColorShade>,
    /// The art the ROM was made from, which `ldh test --on both` holds the
    /// ROM's tiles to (test_rom.rs).
    pub art: ldh_interp::Art,
}

/// The game at `path`, checked as `checked`, lowered, rewritten by `passes` and
/// emitted: its LIR and the RGBDS assembly ldh-gb wrote for it, which
/// `crates/ldh/examples/emit_asm.rs` prints.
pub fn lower_and_emit(
    gbcli: &Path,
    path: &str,
    checked: &Checked<'_>,
    passes: &ldh_opt::Passes,
) -> Result<(ldh_ir::lir::Program, String), CliError> {
    let lowered = lower_and_emit_from(gbcli, path, checked, passes, None)?;
    Ok((lowered.lir, lowered.asm))
}

/// [`lower_and_emit`], powering on in scene `start` where it names one:
/// the boot's scene index, which nothing else in the LIR reads (ldh-gb
/// lifecycle.rs).
pub fn lower_and_emit_from(
    gbcli: &Path,
    path: &str,
    checked: &Checked<'_>,
    passes: &ldh_opt::Passes,
    start: Option<&str>,
) -> Result<Lowered, CliError> {
    // A game the backend refuses is refused before its art is converted,
    // which needs gbcli and the art's files.
    let lir = ldh_lower::lower(checked).map_err(|e| crate::ir::lower_error(path, e))?;
    // The sprites' art, converted by gbcli as `--shot` converts it, so the
    // ROM draws what the interpreter's shot draws (09 ▸ How the language
    // references assets: a sprite without `from` reads
    // assets/sprites/<name>.png, and a missing file stops the build).
    let art = crate::shot::art_for(gbcli, path, checked, "ldh build")?;
    let parts = crate::shot::parts_for(checked.runnable(), &art, "ldh build")?;
    // Each song's RGBDS source, converted by gbcli's `song` op (the song
    // path ▸ Decisions 1); a song with no file, of neither form or wanting
    // the timer stops the build here, naming it.
    let songs = crate::shot::songs_for(gbcli, path, checked.runnable(), "ldh build")?;
    let (sheets, pictures, tilesets, fonts) = match checked.runnable() {
        Some(typed) => (
            ldh_assets::sheets(typed, &art, &parts),
            ldh_assets::pictures(typed, &art),
            // The tiles a map's cells show, which the ROM loads at
            // power-on (ldh-gb tilesets.rs).
            ldh_assets::tilesets(typed, &art),
            // A variable font's glyphs too, which a say in one types
            // (ldh-lower var_says.rs).
            ldh_assets::fonts(typed, &art)
                .into_iter()
                .chain(ldh_assets::variable_fonts(typed, &art))
                .collect(),
        ),
        None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
    };
    // Each palette's BGP byte, which a `bg.pal` write stores.
    let palettes = ldh_assets::palettes(&art);
    let host = ldh_lower::HostArt {
        sheets: &sheets,
        parts: &parts,
        pictures: &pictures,
        fonts: &fonts,
        palettes: &palettes,
        tilesets: &tilesets,
    };
    let mut lir = if sheets.is_empty()
        && pictures.is_empty()
        && tilesets.is_empty()
        && fonts.is_empty()
        && palettes.is_empty()
    {
        lir
    } else {
        ldh_lower::lower_with_host(checked, &host).map_err(|e| crate::ir::lower_error(path, e))?
    };
    ldh_opt::optimize(&mut lir, passes);
    if let Some(name) = start {
        lir.start = lir
            .scenes
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| {
                emit_error(
                    path,
                    ldh_gb::EmitError::Lir(format!("no scene {name} to start in")),
                )
            })?;
    }
    let asm = ldh_gb::emit(&lir).map_err(|e| emit_error(path, e))?;
    let sources = ldh_gb::hugedriver::sources(&lir, &songs).map_err(|e| emit_error(path, e))?;
    Ok(Lowered {
        lir,
        asm,
        sources,
        shades: art.shades.clone(),
        art,
    })
}

/// The files a build writes at `rom`: the ROM, and beside it its `.sym`,
/// `.map` and layout map.
fn outputs(rom: &Path) -> [PathBuf; 4] {
    [
        rom.to_path_buf(),
        rom.with_extension("sym"),
        rom.with_extension("map"),
        rom.with_extension("layout.json"),
    ]
}

/// An earlier build's outputs at `rom` removed before this one starts, so
/// a build that fails leaves none to be read as this game's (review
/// rv121; 07 ▸ Verbs, `ldh build`).
fn remove_outputs(rom: &Path) -> Result<(), CliError> {
    for f in outputs(rom) {
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io_error(&f, &e)),
            _ => {}
        }
    }
    Ok(())
}

pub fn build_verb(a: &BuildArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let g = game::load(path, a.target)?;
    let checked = game::check(path, &g)?;
    // Printed as given, or relative to the working directory (07 ▸ Files
    // are named relative to the working directory); built absolute, since
    // gbcli runs in its own working folder.
    let named = a
        .out
        .as_ref()
        .map_or_else(|| default_out(path), PathBuf::from);
    let rom = std::path::absolute(&named).unwrap_or_else(|_| named.clone());
    let made = build_into(path, &g, &checked, &rom, &a.passes)?;
    if a.out.is_none() {
        ignore_build_folder(&rom)?;
    }
    // The colors a `shade` pin can move beside the art's: the hex entries
    // of each palette a `bg.pal` write names, whose bytes the LIR's
    // `Op::BgPal` sites embed (the shade table ▸ 4).
    let hexes = shade_listing::palette_hexes(&checked.typed, &made.lir);
    let built = Built {
        target: g.target.name(),
        rom: named.display().to_string(),
        sym: named.with_extension("sym").display().to_string(),
        layout: named.with_extension("layout.json").display().to_string(),
        shades: shade_listing::rows(&made.shades, &hexes),
        tiles: crate::budget_tiles::TileBudget::of_scoped(&checked.typed, &made.lir),
    };
    // What the checker cannot say of the build (build_warnings.rs): on
    // stderr, or the envelope's `warnings`.
    let mut warnings = crate::build_warnings::warnings(&g, &checked);
    warnings.extend(crate::build_warnings::clip_warnings(
        &g, &checked, &made.art,
    ));
    let stderr: String = warnings.iter().map(|w| format!("{w}\n")).collect();
    let text = if a.json {
        envelope::ok_warning(&built, &warnings)
    } else {
        // After the summary, the colors the shade rule had to guess, as
        // lines ready to paste back as `shade` pins (the shade table ▸
        // 4); nothing when no color was guessed.
        let mut text = format!(
            "built {}\n  symbols {}\n  layout  {}\n{}",
            built.rom,
            built.sym,
            built.layout,
            shade_listing::listing(&made.shades, &hexes)
        );
        if let Some(t) = &built.tiles {
            t.text(&mut text);
        }
        text
    };
    let stderr = if a.json { String::new() } else { stderr };
    Ok(Output {
        stdout: text,
        stderr,
        exit: ExitCode::Success,
    })
}

/// The default `build/` folder holds a `.gitignore` of `*`, so the ROM
/// and its companions never show as untracked in the game's repository
/// (leaf OESdXA); a file already there is the author's and stays.
fn ignore_build_folder(rom: &Path) -> Result<(), CliError> {
    let Some(dir) = rom.parent() else {
        return Ok(());
    };
    let file = dir.join(".gitignore");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
    {
        Ok(mut f) => std::io::Write::write_all(&mut f, b"*\n").map_err(|e| io_error(&file, &e)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(io_error(&file, &e)),
    }
}

/// ldh-gb's refusal of the game at `path`: exit 5, unsupported, either
/// way. A construct with no pattern-table row is one the backend has yet
/// to build; malformed LIR is a lowering defect, reported as such, as
/// `ldh ir` reports a lowering's internal error (review rv113 F8).
pub fn emit_error(path: &str, e: ldh_gb::EmitError) -> CliError {
    let remedy = match e {
        ldh_gb::EmitError::NoRow(_) => format!(
            "ldh run {path} runs it on the interpreter, which the backend is catching up to"
        ),
        ldh_gb::EmitError::Lir(_) => {
            "a compiler defect: report it with the game that shows it".to_owned()
        }
    };
    CliError::new(ErrorCode::Unsupported, e.to_string(), remedy)
}

pub(crate) fn io_error(p: &Path, e: &std::io::Error) -> CliError {
    CliError::new(
        ErrorCode::IoFailed,
        format!("cannot write `{}`: {e}", p.display()),
        "choose a folder ldh can write with --out",
    )
}

/// gbcli's refusal, verbatim, at the `.ldh` line its section names.
fn build_error(e: BuildError) -> CliError {
    let h = match e {
        BuildError::Io(why) => {
            return CliError::new(ErrorCode::IoFailed, why, "check the temporary folder");
        }
        BuildError::Harness(h) => h,
    };
    match h {
        HarnessError::Gbcli { error, .. }
            if error.code == gbcli_protocol::ErrorCode::ToolchainMissing =>
        {
            CliError::new(ErrorCode::ToolchainMissing, error.message, error.remedy)
        }
        HarnessError::Gbcli { error, .. } => {
            let at = ldh_gb::section_source(&error.message)
                .map(|s| format!("{}:{}: in {}: ", s.file, s.line, s.owner))
                .unwrap_or_default();
            CliError::new(
                ErrorCode::BuildFailed,
                format!("{at}gbcli could not build the ROM: {}", error.message),
                "a compiler defect: report it with the game that shows it",
            )
        }
        other => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("ldh build builds with gbcli: {other}"),
            "LDH_GBCLI names the binary, else gbcli on PATH",
        ),
    }
}

/// A scratch folder's path that no other call makes: the process, the clock
/// and a count, since two calls in one clock tick (parallel tests) got the
/// same path by the clock alone.
pub fn scratch_dir(prefix: &str) -> PathBuf {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("{prefix}-{}-{nanos}-{n}", std::process::id()))
}
