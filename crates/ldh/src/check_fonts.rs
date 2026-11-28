//! `ldh check`'s one read of an asset (09 ▸ Fonts; question 970 (b)): a
//! game that declares a font has its fonts, and only its fonts, converted
//! by gbcli so D-FONT-MISSING-GLYPH can be reported with the checker's own
//! errors. A game with no font, or one the checker already refused, needs
//! no gbcli.

use std::time::{SystemTime, UNIX_EPOCH};

use ldh_check::{SourceFile, SourcesReport};
use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetKind, Program};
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
    // A cheap test before the load and the second check: no source
    // mentions `font`, so none declares one.
    if !sources.iter().any(|s| s.text.contains("font")) {
        return Ok(());
    }
    let game = crate::game::load_with_siblings(path, target)?;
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
    let mut absent = absent_fonts(&checked, typed, &root, &mut plan);
    if plan.is_empty() {
        return finish(sources, report, absent);
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-check-{}-{nanos}", std::process::id()));
    let art = ldh_assets::convert(&crate::build::gbcli(), &plan, &work);
    let _ = std::fs::remove_dir_all(&work);
    let art = art.map_err(|e| error(e, "ldh check"))?;
    let mut fonts = ldh_assets::fonts(typed, &art);
    fonts.extend(ldh_assets::variable_fonts(typed, &art));
    absent.extend(ldh_check::missing_glyphs(&checked, &fonts));
    finish(sources, report, absent)
}

/// Adds `found` to `report`, the whole in file then source order.
pub(crate) fn finish(
    sources: &[SourceFile],
    report: &mut SourcesReport,
    found: Vec<Diagnostic>,
) -> Result<(), CliError> {
    if found.is_empty() {
        return Ok(());
    }
    report.diagnostics.extend(found);
    let file_order = |name: &str| sources.iter().position(|s| s.name == name);
    report
        .diagnostics
        .sort_by_key(|d| (file_order(&d.primary.file), d.primary.start));
    Ok(())
}

/// Leaves out of `plan` each font whose file is absent (no file there, a
/// folder or a dangling link included), and returns
/// D-ASSET-MISSING at each one's declaration: gbcli would stop on it with
/// an io error instead (09 ▸ Fonts). A file that exists but is malformed
/// stays in the plan, and gbcli's message stands.
fn absent_fonts(
    checked: &ldh_check::Checked<'_>,
    typed: &Program,
    root: &std::path::Path,
    plan: &mut ldh_assets::Plan,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let keep: Vec<bool> = plan
        .fonts
        .iter()
        .zip(&plan.manifest.fonts)
        .map(|(name, entry)| {
            // The plan's own file, so this test and gbcli's read agree; a
            // folder there is no file, and a link is followed (review rv210
            // F5).
            let file = std::path::Path::new(&entry.file);
            if file.is_file() {
                return true;
            }
            let decl = typed
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::Font && &a.name == name);
            let span = decl.and_then(|d| {
                let f = checked.program.files.get(d.origin.file.0 as usize)?;
                Some(f.span(d.origin.span.start as usize, d.origin.span.end as usize))
            });
            let Some(span) = span else { return true };
            let rel = file
                .strip_prefix(root)
                .unwrap_or(file)
                .display()
                .to_string();
            found.push(
                Diagnostic::from_catalog(
                    Code::AssetMissing,
                    span,
                    &[("kind", "font"), ("name", name), ("path", &rel)],
                )
                .expect("08's template, filled with its holes"),
            );
            false
        })
        .collect();
    let mut it = keep.iter();
    plan.manifest.fonts.retain(|_| *it.next().unwrap_or(&true));
    let mut it = keep.iter();
    plan.fonts.retain(|_| *it.next().unwrap_or(&true));
    found
}
