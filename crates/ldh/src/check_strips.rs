//! `ldh check`'s read of the tilesets' strips (09 ▸ Tileset): a game whose
//! maps draw a tileset has its strip's size read from the PNG's header, so
//! D-TILES-STRIP-SIZE is reported with the checker's own errors. No gbcli
//! runs: the header is the whole read.

use ldh_check::{SourceFile, SourcesReport};
use ldh_ir::ast::AssetKind;
use ldh_target::Target;

use crate::check_fonts::finish;
use crate::error::CliError;
use crate::shot::root;

/// Adds the D-TILES-STRIP-SIZE of the game `sources` (read from `path`)
/// to `report`, in file then source order, when `report` has no error and
/// the game declares a tileset a map draws.
pub fn add_strip_sizes(
    path: &str,
    sources: &[SourceFile],
    target: Option<Target>,
    report: &mut SourcesReport,
) -> Result<(), CliError> {
    if report.has_errors() {
        return Ok(());
    }
    // A cheap test before the load and the second check: no source says
    // `cell`, so no map is of a cell size to fit.
    if !sources.iter().any(|s| s.text.contains("cell")) {
        return Ok(());
    }
    let game = crate::game::load(path, target)?;
    let Some(checked) = game.check().checked else {
        return Ok(());
    };
    let Some(typed) = checked.runnable() else {
        return Ok(());
    };
    if !typed.assets.iter().any(|a| a.kind == AssetKind::Tiles) {
        return Ok(());
    }
    let root = root(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    let strips = ldh_assets::strip_sizes(typed, &root);
    finish(
        sources,
        report,
        ldh_check::strip_size_faults(&checked, &strips),
    )
}
