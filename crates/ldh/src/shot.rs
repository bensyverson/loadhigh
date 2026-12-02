//! `ldh run --shot FILE`'s host side (07 ▸ Portability): the game's art
//! converted by gbcli before the run (ldh-assets), the interpreter's
//! framebuffer after it (ldh-interp), and the PNG (ldh-assets' writer).
//! This module finds gbcli, makes the conversion's working folder, and
//! maps what fails to the CLI's errors.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ldh_assets::AssetError;
use ldh_gbcli::HarnessError;
use ldh_help::ErrorCode;
use ldh_interp::Art;
use ldh_ir::ast::Program;
use ldh_ir::lir::PartsArt;
use serde::Serialize;

use crate::error::CliError;

/// A shot written: its file and size.
#[derive(Serialize)]
pub struct ShotFile {
    pub file: String,
    pub width: u16,
    pub height: u16,
}

/// `Scale` times up a framebuffer nearest neighbour: each shade becomes a
/// `scale` × `scale` block. Nearest, not smoothed, since a shot is read
/// for its shapes (a glyph, a HUD row). `scale` 1 is the screen itself.
pub fn scaled(width: u16, height: u16, shades: &[u8], scale: u32) -> (u16, u16, Vec<u8>) {
    if scale <= 1 {
        return (width, height, shades.to_vec());
    }
    let (w, h) = (usize::from(width), usize::from(height));
    let n = scale as usize;
    let mut out = Vec::with_capacity(w * n * h * n);
    for row in shades.chunks(w.max(1)).take(h) {
        let start = out.len();
        for &s in row {
            for _ in 0..n {
                out.push(s);
            }
        }
        let line = out[start..].to_vec();
        for _ in 1..n {
            out.extend_from_slice(&line);
        }
    }
    (
        width.saturating_mul(scale as u16),
        height.saturating_mul(scale as u16),
        out,
    )
}

/// The folder a game's asset paths resolve against: PATH when it is a
/// folder, else the file's.
pub fn root(path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_dir() {
        p.to_owned()
    } else {
        p.parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_owned)
    }
}

/// The art of the game at `path`, checked as `checked`, converted by
/// gbcli; a game with none, or one the checker refused (which does not
/// run), needs no gbcli.
pub fn art(path: &str, checked: &ldh_check::Checked<'_>) -> Result<Art, CliError> {
    art_for(&crate::build::gbcli(), path, checked, "--shot")
}

/// [`art`] converted by the gbcli at `binary`, for `purpose`, which its
/// errors name (`--shot`, `ldh build`). Every literal drawn in a declared
/// font is then checked against the glyphs converted: one the font lacks
/// is `check_failed` with D-FONT-MISSING-GLYPH (08 Revision 1141), so
/// every verb that converts the art reports it. A tileset strip that does
/// not fit its maps' cell size is refused first, as D-TILES-STRIP-SIZE.
pub fn art_for(
    binary: &Path,
    path: &str,
    checked: &ldh_check::Checked<'_>,
    purpose: &str,
) -> Result<Art, CliError> {
    if let Some(typed) = checked.runnable() {
        // A strip that does not fit its maps' cell size is refused before
        // gbcli converts it (D-TILES-STRIP-SIZE; the header is the read).
        let root = root(path);
        let root = std::path::absolute(&root).unwrap_or(root);
        let strips = ldh_assets::strip_sizes(typed, &root);
        let misfit = ldh_check::strip_size_faults(checked, &strips);
        if let Some(first) = misfit.first() {
            let remedy = first.remedy.clone().unwrap_or_default();
            return Err(crate::game::check_failed(path, &misfit, remedy));
        }
    }
    let art = converted(binary, path, checked.runnable(), purpose)?;
    if let Some(typed) = checked.runnable() {
        let mut fonts = ldh_assets::fonts(typed, &art);
        fonts.extend(ldh_assets::variable_fonts(typed, &art));
        let missing = ldh_check::missing_glyphs(checked, &fonts);
        if let Some(first) = missing.first() {
            let remedy = first.remedy.clone().unwrap_or_default();
            return Err(crate::game::check_failed(path, &missing, remedy));
        }
    }
    Ok(art)
}

/// [`art`] converted by ldh-art, with no gbcli: the interpreter's art for
/// a host that cannot run it (a browser), and the pure converter's check
/// against gbcli's (tests/it/art_differential.rs). No verb calls it yet:
/// `ldh build` and `ldh run` keep gbcli, which stays the oracle. A game
/// with a font, pixel text or a `dmg` sheet is refused by name.
pub fn art_pure(path: &str, checked: &ldh_check::Checked<'_>) -> Result<Art, CliError> {
    let Some(typed) = checked.runnable() else {
        return Ok(Art::default());
    };
    let root = root(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    ldh_assets::convert_pure(&ldh_assets::plan(typed, &root)).map_err(|e| error(e, "--shot"))
}

/// The art of the accepted program `typed` at `path`, converted by the
/// gbcli at `binary` for `purpose`.
fn converted(
    binary: &Path,
    path: &str,
    typed: Option<&Program>,
    purpose: &str,
) -> Result<Art, CliError> {
    let Some(typed) = typed else {
        return Ok(Art::default());
    };
    // Absolute, since gbcli reads a manifest's relative paths from its own
    // working folder, not ours.
    let root = root(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    let plan = ldh_assets::plan(typed, &root);
    if plan.is_empty() {
        return Ok(Art::default());
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-shot-{}-{nanos}", std::process::id()));
    let art = ldh_assets::convert(binary, &plan, &work);
    let _ = std::fs::remove_dir_all(&work);
    art.map_err(|e| error(e, purpose))
}

/// Each song of the accepted program `typed` at `path` converted by the
/// gbcli at `binary` (ldh-assets' `songs`), for `purpose`, which its
/// errors name; none, and no gbcli, for a program with no `song`.
pub fn songs_for(
    binary: &Path,
    path: &str,
    typed: Option<&Program>,
    purpose: &str,
) -> Result<Vec<ldh_ir::lir::SongArt>, CliError> {
    let Some(typed) = typed else {
        return Ok(Vec::new());
    };
    let root = root(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-songs-{}-{nanos}", std::process::id()));
    let songs = ldh_assets::songs(binary, typed, &root, &work);
    let _ = std::fs::remove_dir_all(&work);
    songs.map_err(|e| error(e, purpose))
}

/// Each parted sprite of `typed` composed from `art` (ldh-assets'
/// `parts`), for `purpose`, which its errors name.
pub fn parts_for(
    typed: Option<&Program>,
    art: &Art,
    purpose: &str,
) -> Result<Vec<PartsArt>, CliError> {
    match typed {
        Some(t) => ldh_assets::parts::parts(t, art).map_err(|e| error(e, purpose)),
        None => Ok(Vec::new()),
    }
}

/// What the interpreter's run reads of the parted sprites (change.rs ▸
/// Placement): each one's composed art, which its frames draw, each
/// part's tiles, two a slot it draws in (question 484 (a)), and the scenes
/// that hold each sprite, from ldh-lower's `holds`, the table the ROM's
/// stream reads (question 803 (a)).
pub fn placement(
    checked: &ldh_check::Checked<'_>,
    typed: &Program,
    parts: Vec<PartsArt>,
) -> ldh_interp::Placement {
    let mut p = ldh_interp::Placement {
        holds: ldh_lower::holds(checked).unwrap_or_default(),
        ..ldh_interp::Placement::default()
    };
    for art in parts {
        if let Some(a) = typed.assets.iter().find(|a| a.name == art.name) {
            for (i, part) in a.parts.iter().enumerate() {
                p.part_tiles
                    .insert((a.name.clone(), part.name.clone()), art.part_tiles(i));
            }
        }
        p.parts.insert(art.name.clone(), art);
    }
    p
}

/// The interpreter's placement for the game at `path` ([`placement`]):
/// from `art` when the caller converted it (`--shot`), else from the art
/// converted here when the program has a parted sprite, since a part
/// change streams by its slots' tiles whatever the flags (question 803
/// (a)), a variable font, whose glyphs' widths lay its text out (leaf
/// Wd6vYo), or a `stamp`, which draws the sprite's frame from its sheet
/// (04 §7 ▸ Canvases, Revision 1860); none for a program without any of
/// them, which needs no gbcli.
pub fn placement_for(
    path: &str,
    checked: &ldh_check::Checked<'_>,
    art: Option<&Art>,
) -> Result<ldh_interp::Placement, CliError> {
    let Some(typed) = checked.runnable() else {
        return Ok(ldh_interp::Placement::default());
    };
    let converted;
    let shot = art.is_some();
    let stamps = ldh_ir::canvas::stamps::any(typed);
    let (art, purpose) = match art {
        Some(art) => (art, "--shot"),
        None if typed.assets.iter().any(|a| !a.parts.is_empty()) => {
            converted = art_for(&crate::build::gbcli(), path, checked, PARTED)?;
            (&converted, PARTED)
        }
        None if has_variable_font(typed) => {
            converted = art_for(&crate::build::gbcli(), path, checked, VARIABLE)?;
            (&converted, VARIABLE)
        }
        None if ldh_ir::canvas::stamps::any(typed) => {
            converted = art_for(&crate::build::gbcli(), path, checked, STAMPS)?;
            (&converted, STAMPS)
        }
        None => return Ok(ldh_interp::Placement::default()),
    };
    let parts = parts_for(Some(typed), art, purpose)?;
    let mut p = placement(checked, typed, parts);
    p.fonts = ldh_assets::variable_fonts(typed, art)
        .into_iter()
        .map(|f| (f.name.clone(), f))
        .collect();
    // A `sprites cycle` scene's order counts the objects of the sheets the
    // shot draws (ldh-interp cycle.rs), and a `stamp` draws from its
    // sprite's sheet (ldh-interp canvas.rs).
    if shot || stamps {
        p.sheets = art
            .images
            .iter()
            .filter(|(_, i)| i.asset.kind == gbcli_protocol::ImageKind::Sprites)
            .map(|(name, i)| (name.clone(), i.clone()))
            .collect();
    }
    Ok(p)
}

/// What a run converts the game's art for when it has a parted sprite,
/// as its errors name it: the whole game's art converts in one request,
/// so a failure may be any file's, which gbcli's message names (review
/// rv172 F3).
const PARTED: &str = "the run, which composes the game's parted sprites";

/// What a run converts the game's art for when it draws in a variable
/// font, as its errors name it.
const VARIABLE: &str = "the run, which lays out text in the game's variable fonts";

/// What a run converts the game's art for when it stamps a sprite onto a
/// canvas, as its errors name it.
const STAMPS: &str = "the run, which stamps a sprite onto a canvas";

/// What a missing gbcli costs a game that stamps: the interpreter draws a
/// stamp from the sprite's converted art, which only gbcli makes.
const STAMPS_NEED_GBCLI: &str = "; a game that stamps a sprite onto a canvas needs gbcli to run, \
     trace and test (ldh check needs none)";

/// Whether `typed` declares a variable font.
fn has_variable_font(typed: &Program) -> bool {
    typed.assets.iter().any(|a| {
        matches!(
            a.data,
            ldh_ir::ast::AssetData::Font {
                width: ldh_ir::ast::FontWidth::Variable
            }
        )
    })
}

/// The CLI's error for a conversion that failed: gbcli's own refusal is
/// `build_failed` with its message and remedy kept (07: never rewritten).
pub(crate) fn error(e: AssetError, purpose: &str) -> CliError {
    match e {
        AssetError::Gbcli(HarnessError::Gbcli { error, .. }) => CliError::new(
            ErrorCode::BuildFailed,
            format!(
                "gbcli could not convert the art for {purpose}: {}: {}",
                error.code, error.message
            ),
            error.remedy,
        ),
        AssetError::Gbcli(h) => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("cannot convert the game's art with gbcli for {purpose}: {h}"),
            format!(
                "{}; LDH_GBCLI names the binary, else gbcli on PATH{}",
                h.remedy(),
                if purpose == STAMPS {
                    STAMPS_NEED_GBCLI
                } else {
                    ""
                }
            ),
        ),
        AssetError::Unreadable { path, why } => CliError::new(
            ErrorCode::IoFailed,
            format!(
                "cannot read gbcli's converted art at `{}`: {why}",
                path.display()
            ),
            "check the temporary folder's free space and permissions",
        ),
        AssetError::Unpadded { path, why } => CliError::new(
            ErrorCode::BuildFailed,
            format!("cannot pad the frames of `{path}` to 8x16 objects for {purpose}: {why}"),
            "draw the sheet in whole frames of its declared size",
        ),
        AssetError::Parts { sprite, why } => CliError::new(
            ErrorCode::BuildFailed,
            format!("cannot compose the parts of sprite `{sprite}` for {purpose}: {why}"),
            "draw a parted sprite's sheet with a row for each variant of its first part and a column for each frame, and each later part's with a row for each first-part variant and a column for each of its own",
        ),
        AssetError::OpaqueWhite { sheet, file } => CliError::new(
            ErrorCode::BuildFailed,
            format!(
                "the sheet `{sheet}` (`{file}`) paints a color gbcli's DMG shade rule makes white (shade 0), which no sprite can show on the DMG, its color 0 being clear; with no `palettes.dmg` given, the rule stretches the colors the project's art holds over the four shades, so where no art paints white the lightest color painted is shade 0"
            ),
            "paint the sprite in light gray (#aaaaaa), dark gray (#555555) and black, or give the project white art, and leave clear what should show the background",
        ),
        AssetError::Art(e) => CliError::new(
            ErrorCode::BuildFailed,
            format!("cannot convert the game's art for {purpose} without gbcli: {e}"),
            "convert it with gbcli (the default), or draw the image as a PNG in a shape the converter reads",
        ),
        AssetError::SongMissing { song, path } => CliError::new(
            ErrorCode::BuildFailed,
            format!("song {song}: {path} not found"),
            match path.strip_suffix(".uge") {
                Some(stem) if path.starts_with("assets/song/") => format!(
                    "add {path} (or song text as {stem}.song, `gbcli help music`), or name the \
                     file: song {song} from \"path\""
                ),
                _ => format!("add {path}, or name another file: song {song} from \"path\""),
            },
        ),
        AssetError::SongAmbiguous { song, paths } => CliError::new(
            ErrorCode::BuildFailed,
            format!(
                "song {song}: both {} and {} are there, and either could be the song",
                paths[0], paths[1]
            ),
            format!(
                "remove the one that is not the song, or name it: song {song} from \"{}\"",
                paths[0]
            ),
        ),
        AssetError::SongUnreadable {
            song,
            path,
            why,
            remedy,
        } => CliError::new(
            ErrorCode::BuildFailed,
            format!(
                "song {song}: {path} is neither a hUGETracker .uge nor song text for {purpose}: {why}"
            ),
            format!("{remedy}; a song file's forms are in `gbcli help music`"),
        ),
        AssetError::SongTimer { song, path } => CliError::new(
            ErrorCode::BuildFailed,
            format!(
                "song {song}: {path} asks to be played by the timer (timer on), and the ROM plays a \
                 song once a frame"
            ),
            format!("write `timer off` in {path}'s song text (hUGETracker: untick the timer)"),
        ),
        AssetError::Mismatch(why) => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("gbcli's `assets` answer does not match the request: {why}"),
            format!(
                "install the gbcli whose protocol is {}",
                gbcli_protocol::PROTOCOL_VERSION
            ),
        ),
    }
}
