//! `ldh check`'s read of the tilesets' strips (09 ▸ Tileset): a game whose
//! maps draw a tileset has its strip's size read from the PNG's header, so
//! D-TILES-STRIP-SIZE is reported with the checker's own errors. No gbcli
//! runs: the header is the whole read.

use ldh_check::{SourceFile, SourcesReport};
use ldh_ir::ast::AssetKind;
use ldh_syntax::ast::ItemKind;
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
    let game = crate::game::load_with_siblings(path, target)?;
    // A cheap test before the second check: no source declares a map, so
    // no cell size is there to fit (a map's `cell` defaults to 8, so the
    // word's absence from the text proves nothing).
    if !game
        .parses
        .iter()
        .any(|p| p.file().items().any(|i| i.kind == ItemKind::Map))
    {
        return Ok(());
    }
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
