//! The program's `song` declarations as LIR's [`lir::Song`]s, in
//! declaration order (the typed AST lists assets by name; gotchas
//! 2026-11-13), which hUGEDriver's linking reads (ldh-gb hugedriver.rs).

use ldh_ir::{ast, lir};

/// Every `song` `p` declares, in declaration order.
pub(crate) fn songs(p: &ast::Program) -> Vec<lir::Song> {
    let mut songs: Vec<&ast::AssetDecl> = p
        .assets
        .iter()
        .filter(|a| a.kind == ast::AssetKind::Song)
        .collect();
    songs.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    songs
        .into_iter()
        .map(|a| lir::Song {
            name: a.name.clone(),
        })
        .collect()
}
