//! D-TILES-STRIP-SIZE (08; 09 ▸ Tileset): a `tiles` strip whose size does
//! not fit its maps' cell size, so a kind would draw some other kind's
//! pixels, or blank, on both executors. A kind is `cell` x `cell` pixels
//! and the kinds sit across the strip a cell's width at a time (ldh-interp
//! `ConvertedImage::kind_tile`), so both sides must be whole cells. The
//! strip's size is its file's, which only a host reads, so like
//! [`crate::missing_glyphs`] this is a function of the checked program and
//! what the host read ([`ldh_ir::lir::StripSize`]); [`crate::check`] reads
//! no asset.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetData, AssetKind};
use ldh_ir::lir::StripSize;

use crate::Checked;

/// D-TILES-STRIP-SIZE for each of `strips` that a map drawing its tileset
/// does not fit, at the `tiles` declaration, in declaration order; none for
/// a refused program. A tileset drawn by maps of two cell sizes is judged
/// against the first that it does not fit.
pub fn strip_size_faults(checked: &Checked<'_>, strips: &[StripSize]) -> Vec<Diagnostic> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    let files = checked.program.files;
    let mut found: Vec<(u32, u32, Diagnostic)> = Vec::new();
    for (i, decl) in typed.assets.iter().enumerate() {
        if decl.kind != AssetKind::Tiles || matches!(decl.data, AssetData::AnimTiles(_)) {
            continue;
        }
        let Some(strip) = strips.iter().find(|s| s.name == decl.name) else {
            continue;
        };
        let misfit = typed.assets.iter().find_map(|m| match &m.data {
            AssetData::Map(d) if d.tileset.index() == i && misfits(strip, d.cell) => Some(d.cell),
            _ => None,
        });
        let (Some(cell), Some(file)) = (misfit, files.get(decl.origin.file.0 as usize)) else {
            continue;
        };
        let span = file.span(
            decl.origin.span.start as usize,
            decl.origin.span.end as usize,
        );
        let cell = u32::from(cell);
        let size = format!("{}x{}", strip.width, strip.height);
        let fix = format!(
            "{}x{}",
            whole_cells(strip.width, cell),
            whole_cells(strip.height, cell)
        );
        let d = Diagnostic::from_catalog(
            Code::TilesStripSize,
            span,
            &[
                ("name", &decl.name),
                ("file", &strip.file),
                ("size", &size),
                ("cell", &cell.to_string()),
                ("fix", &fix),
            ],
        )
        .expect("08's template, filled with its holes");
        found.push((decl.origin.file.0, decl.origin.span.start, d));
    }
    found.sort_by_key(|(f, at, _)| (*f, *at));
    found.into_iter().map(|(_, _, d)| d).collect()
}

/// Whether `strip` is not whole `cell` x `cell` kinds.
fn misfits(strip: &StripSize, cell: u8) -> bool {
    let cell = u32::from(cell.max(1));
    strip.width == 0
        || strip.height == 0
        || !strip.width.is_multiple_of(cell)
        || !strip.height.is_multiple_of(cell)
}

/// `side` rounded up to whole `cell`s, at least one; a header can claim a
/// size with no multiple of `cell` above it, which rounds down instead.
fn whole_cells(side: u32, cell: u32) -> u32 {
    side.checked_next_multiple_of(cell)
        .unwrap_or(side - side % cell)
        .max(cell)
}
