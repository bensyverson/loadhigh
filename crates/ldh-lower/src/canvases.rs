//! Canvases on the cartridge (06 ▸ Memory layout ▸ Canvases, Revision
//! 1545): not built. A program that declares one is refused at its first
//! canvas, in declaration order, drawn on or not, since a canvas is state
//! from power-on whose buffer, dirty bits and tile slots the backend does
//! not lay out yet. The interpreter runs it (ldh-interp canvas.rs), so the
//! refusal is [`LowerError::Unsupported`], whose remedy is `ldh run`.

use ldh_ir::ast::{AssetKind, declaration_order};

use crate::LowerError;
use crate::model::Model;

/// [`LowerError::Unsupported`] at the program's first canvas, if it
/// declares one.
pub(crate) fn refuse(m: &Model<'_>) -> Result<(), LowerError> {
    match declaration_order(m.p)
        .into_iter()
        .find(|d| d.kind == AssetKind::Canvas)
    {
        Some(d) => Err(LowerError::Unsupported {
            what: format!("a canvas `{}`", d.name),
            at: m.at(&d.origin),
        }),
        None => Ok(()),
    }
}
