//! The sprites a `stamp` draws on the cartridge (04 §7 ▸ Canvases,
//! Revision 1860): each stamped sprite's frames baked from the art the
//! host converted ([`ldh_ir::lir::bake_frame`], the reading the
//! interpreter stamps from), cut at the declared frame, for ldh-gb's
//! table. A sprite no `stamp` names takes no bytes.

use ldh_ir::ast::{self, AssetData};
use ldh_ir::canvas::stamps;
use ldh_ir::lir::{SheetArt, StampSheet, bake_frame};

use crate::LowerError;

/// An object of the 8x16 units the sheets are made of (sprites.rs).
const OBJECT_ROWS: usize = 16;

fn unsupported(what: String) -> LowerError {
    LowerError::Unsupported {
        what,
        at: String::new(),
    }
}

/// One entry for each sprite in the typed AST's order (by name), Some for
/// those a `stamp` names, from `art` by name; empty for a program that
/// stamps nothing. With no art at all (the early pass `ldh build` makes to
/// refuse what the backend cannot lower before it converts anything) a
/// stamped sprite's sheet has no frames; given some art, a stamped sprite
/// without any is refused by name.
pub(crate) fn place(
    p: &ast::Program,
    art: &[SheetArt],
) -> Result<Vec<Option<StampSheet>>, LowerError> {
    let calls = stamps::calls(p);
    if calls.is_empty() {
        return Ok(Vec::new());
    }
    let named: Vec<_> = calls.iter().filter_map(|c| stamps::sprite_of(c)).collect();
    let mut out = Vec::new();
    for (i, d) in p.assets.iter().enumerate() {
        let AssetData::Sprite { size, .. } = &d.data else {
            continue;
        };
        if !named.iter().any(|a| a.index() == i) {
            out.push(None);
            continue;
        }
        let Some(sheet) = art.iter().find(|s| s.name == d.name) else {
            if art.is_empty() {
                out.push(Some(StampSheet {
                    name: d.name.clone(),
                    frames: Vec::new(),
                }));
                continue;
            }
            return Err(unsupported(format!(
                "a `stamp` of sprite `{}`, which the host gave no art for",
                d.name
            )));
        };
        if size.width > 255 || size.height > 255 || sheet.frames.len() > 255 {
            return Err(unsupported(format!(
                "a `stamp` of sprite `{}` of {}x{} pixels and {} frames (at most 255 of each)",
                d.name,
                size.width,
                size.height,
                sheet.frames.len()
            )));
        }
        out.push(Some(StampSheet {
            name: d.name.clone(),
            frames: (sheet.frames.iter())
                .map(|f| bake_frame(&sheet.tiles, f, OBJECT_ROWS, (size.width, size.height)))
                .collect(),
        }));
    }
    Ok(out)
}
