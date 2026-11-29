//! The order a program's sprites are placed and streamed in.

use super::{AssetId, KindDecl, Program};

/// The sprites the program's kinds draw, in the order the backend places
/// them: each kind's sprite, in declaration order, once. A sprite no kind
/// draws is not in the list, and cannot be spawned.
///
/// This is the stream's order too. The backend lays a parted sprite's
/// descriptor down in this order, and the drain walks the parted sprites as
/// they were laid down (04 §7 ▸ Sprite parts), so the interpreter queues a
/// waiting part by this order as well: a tick with two sprites waiting
/// otherwise streams one on the cartridge and the other in the run.
pub fn sprite_order(p: &Program) -> Vec<AssetId> {
    // The typed AST's lists are in name order; declaration order is by
    // file, then byte offset (ldh-lower's walk order, as `declaration_order`
    // recovers it for the assets).
    let mut kinds: Vec<&KindDecl> = p.kinds.iter().collect();
    kinds.sort_by_key(|k| (k.origin.file, k.origin.span.start));
    let mut out: Vec<AssetId> = Vec::new();
    for k in kinds {
        let Some(a) = k.sprite else { continue };
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}
