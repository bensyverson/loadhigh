//! `tile_at(m, cx, cy)` and `settile(m, x, y, tile)` (05 ▸ The one map
//! read the kernel needs; rulings ▸ Twelfth round 8, Forty-third round 3):
//! `tile_at`'s result and `settile`'s `tile` are a kind of the map's
//! tileset, `Tile(set)`. Where the call names a map declaration, its
//! tileset is the map's; through a handle (a parameter, `Level.map`) it is
//! not followed here (D-TILE-AT-TILESETS's flow, tile_flow.rs, is today's
//! checker's), and stays a defect.

use ldh_ir::ast::Type;

use super::super::resolve::Res;
use super::super::tree::{Call, ExprKind};
use super::Elab;
use super::call_args::written_value;
use crate::symbols::Def;
use crate::ty::AssetKind;

impl<'a> Elab<'a, '_> {
    /// The tile kind type of the map `c` names as its first argument,
    /// where that argument is a map declaration's name with a known
    /// tileset.
    pub(super) fn map_tile_type(&self, c: &Call<'a>) -> Option<Type> {
        let m = c.args.first().and_then(written_value)?;
        let ExprKind::Name(name) = m.kind else {
            return None;
        };
        if self.names.by_origin.get(&m.origin) != Some(&Res::Item(Def::Asset(AssetKind::Map))) {
            return None;
        }
        let set = self.decls.map_sets.get(name)?;
        let (id, _) = self.decls.asset(set)?;
        Some(Type::Tile(id))
    }
}
