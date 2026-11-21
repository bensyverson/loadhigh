//! `bg.pal = NAME` on the ROM (04 §7 ▸ The background's palette; 05 ▸
//! Fades and flicker; leaf JyB5G2): [`Op::BgPal`](lir::Op::BgPal) stores
//! the palette's BGP byte in the work-RAM word [`WORD`], which ldh-gb
//! resets to `$E4` at each scene start and publishes with the tick's
//! frame, composed with a fade's shift through [`COMPOSED`]. The byte is
//! gbcli's, handed in by the host ([`lir::PaletteArt`]); a palette it gave
//! none for is lowered with none, which ldh-gb refuses to emit, so
//! `ldh build`'s first pass, made before the art is converted, lowers.
//! Kept only when code the trails reach sets `bg.pal`, so a program that
//! never does lays out and emits as it did before.

use ldh_ir::ast::{self, AssetKind, BuiltinValue, Name, PlaceBase, StmtKind};
use ldh_ir::lir;

use crate::model::Model;
use crate::reach::visit_reach;

/// The palette `bg.pal` last set, its BGP byte.
pub(crate) const WORD: &str = "wBgPal";
/// The next frame's BGP: [`WORD`]'s shades through the fade's palette,
/// composed as the tick publishes (ldh-gb queue.asm ▸ Publish).
pub(crate) const COMPOSED: &str = "wBgp";

/// Whether `place` is `bg.pal`.
pub(crate) fn is_bg_pal(place: &ast::Place) -> bool {
    matches!(
        place.base,
        PlaceBase::Name(Name::Builtin(BuiltinValue::BgPal))
    )
}

/// Whether code the trails reach sets `bg.pal`.
pub(crate) fn any(m: &Model<'_>) -> bool {
    let mut found = false;
    for t in m
        .kind_trails
        .iter()
        .chain(&m.scene_trails)
        .flatten()
        .filter(|t| !t.is_branch())
    {
        visit_reach(m, t.block, &mut |s| {
            found |= matches!(&s.kind, StmtKind::Assign { place, .. } if is_bg_pal(place));
        });
        if found {
            break;
        }
    }
    found
}

/// The words `bg.pal` keeps, one byte each, when code sets it.
pub(crate) fn words(m: &Model<'_>) -> Vec<(String, u16)> {
    if any(m) {
        vec![(WORD.to_owned(), 1), (COMPOSED.to_owned(), 1)]
    } else {
        Vec::new()
    }
}

/// Every declared palette with the byte `host` gives it, when code sets
/// `bg.pal`; none otherwise.
pub(crate) fn palettes(m: &Model<'_>, host: &[lir::PaletteArt]) -> Vec<lir::Palette> {
    if !any(m) {
        return Vec::new();
    }
    declared(m.p)
        .map(|a| lir::Palette {
            name: a.name.clone(),
            byte: host.iter().find(|h| h.name == a.name).map(|h| h.byte),
        })
        .collect()
}

/// Palette `a`'s index among [`palettes`].
pub(crate) fn index(p: &ast::Program, a: ast::AssetId) -> Option<usize> {
    let name = &p.assets.get(a.index())?.name;
    declared(p).position(|d| &d.name == name)
}

fn declared(p: &ast::Program) -> impl Iterator<Item = &ast::AssetDecl> {
    p.assets.iter().filter(|a| a.kind == AssetKind::Palette)
}
