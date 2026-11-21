//! `ldh check`'s one read of an asset (09 ▸ Fonts; question 970 (b)): a
//! game that declares a font has its fonts, and only its fonts, converted
//! by gbcli so D-FONT-MISSING-GLYPH can be reported with the checker's own
//! errors. A game with no font, or one the checker already refused, needs
//! no gbcli.

use std::time::{SystemTime, UNIX_EPOCH};

use ldh_check::{SourceFile, SourcesReport};
use ldh_ir::ast::AssetKind;
use ldh_target::Target;

use crate::error::CliError;
use crate::shot::{error, root};

/// Adds the D-FONT-MISSING-GLYPH of the game `sources` (read from `path`)
/// to `report`, in file then source order, when `report` has no error and
/// the game declares a font.
pub fn add_missing_glyphs(
    path: &str,
    sources: &[SourceFile],
    target: Option<Target>,
    report: &mut SourcesReport,
) -> Result<(), CliError> {
    if report.has_errors() {
        return Ok(());
    }
    let game = crate::game::load(path, target)?;
    let Some(checked) = game.check().checked else {
        return Ok(());
    };
    let Some(typed) = checked.runnable() else {
        return Ok(());
    };
    if !typed.assets.iter().any(|a| a.kind == AssetKind::Font) {
        return Ok(());
    }
    let root = root(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    let mut plan = ldh_assets::plan(typed, &root);
    // Fonts alone: no image is read.
    plan.manifest.images.clear();
    plan.images.clear();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-check-{}-{nanos}", std::process::id()));
    let art = ldh_assets::convert(&crate::build::gbcli(), &plan, &work);
    let _ = std::fs::remove_dir_all(&work);
    let art = art.map_err(|e| error(e, "ldh check"))?;
    let mut fonts = ldh_assets::fonts(typed, &art);
    fonts.extend(ldh_assets::variable_fonts(typed, &art));
    let missing = ldh_check::missing_glyphs(&checked, &fonts);
    if missing.is_empty() {
        return Ok(());
    }
    report.diagnostics.extend(missing);
    let file_order = |name: &str| sources.iter().position(|s| s.name == name);
    report
        .diagnostics
        .sort_by_key(|d| (file_order(&d.primary.file), d.primary.start));
    Ok(())
}
