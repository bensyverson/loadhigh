//! `tile_at(m, cx, cy)` and `settile(m, x, y, tile)` (05 ▸ The one map
//! read the kernel needs; rulings ▸ Twelfth round 8, Forty-third round 3):
//! `tile_at`'s result and `settile`'s `tile` are a kind of the map's
//! tileset, `Tile(set)`. Where the call names a map declaration, its
//! tileset is the map's. Through a handle (a parameter, `Level.map`, the
//! scene's `map`) it is the one tileset every map the program declares
//! shares; where the maps have several, which one a handle holds is
//! D-TILE-AT-TILESETS's flow (tile_flow.rs, today's checker's), not
//! followed here, and it stays a defect. And the map handles themselves:
//! `Level.map` and the bare `map`.

use ldh_ir::ast::{BuiltinValue, Expr as Typed, ExprKind as TKind, Name, Origin, SceneId, Type};

use super::super::resolve::Res;
use super::super::tree::{Call, Expr, ExprKind};
use super::call_args::written_value;
use super::{Elab, Val};
use crate::symbols::Def;
use crate::ty::AssetKind;

const MAP: Type = Type::Asset(ldh_ir::ast::AssetKind::Map);

impl<'a> Elab<'a, '_> {
    /// The tile kind type of the map `c` passes as its first argument: a
    /// map declaration's tileset, or through a handle the one tileset of
    /// every declared map ([`Self::handle_tileset`]).
    pub(super) fn map_tile_type(&self, c: &Call<'a>) -> Option<Type> {
        let m = c.args.first().and_then(written_value)?;
        let declared = matches!(m.kind, ExprKind::Name(_))
            && self.names.by_origin.get(&m.origin) == Some(&Res::Item(Def::Asset(AssetKind::Map)));
        let set = match m.kind {
            ExprKind::Name(name) if declared => *self.decls.map_sets.get(name)?,
            _ => self.handle_tileset()?,
        };
        let (id, _) = self.decls.asset(set)?;
        Some(Type::Tile(id))
    }

    /// The tileset every map the program declares is of, where there is at
    /// least one map and each one's tileset is known and the same: what
    /// any map handle holds.
    fn handle_tileset(&self) -> Option<&'a str> {
        let mut maps = self
            .decls
            .syms
            .defs
            .iter()
            .filter(|(_, d)| **d == Def::Asset(AssetKind::Map))
            .map(|(n, _)| self.decls.map_sets.get(n).copied());
        let first = maps.next()??;
        maps.all(|s| s == Some(first)).then_some(first)
    }

    /// `S.map`, scene `S`'s map (03 ▸ Naming a scene's field): a `map`
    /// handle, `SceneMap(S)`. Any other base stays a defect.
    #[inline(never)]
    pub(super) fn map_of(&mut self, e: &Expr<'a>, base: &Expr<'a>) -> Val {
        if let ExprKind::Name(n) = base.kind
            && let Some(&res @ Res::Item(Def::Scene)) = self.names.by_origin.get(&base.origin)
            && let Some(id) = self.decls.scenes.id(n)
        {
            self.resolved(base.origin, res);
            return Val::Typed(Typed {
                ty: MAP,
                origin: e.origin,
                kind: TKind::SceneMap(SceneId(id)),
            });
        }
        let why = self.defect(e.origin, "not yet elaborated: a map".to_owned());
        Val::unknown(e.origin, why)
    }

    /// The bare `map`, the current scene's map (04 §7), a `map` handle.
    #[inline(never)]
    pub(super) fn scene_map(&mut self, origin: Origin) -> Val {
        Val::Typed(Typed {
            ty: MAP,
            origin,
            kind: TKind::Name(Name::Builtin(BuiltinValue::Map)),
        })
    }
}
