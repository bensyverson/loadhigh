//! Map handles and the calls typed through them (05 ▸ The one map read the
//! kernel needs; rulings ▸ Twelfth round 8, Forty-third round 3,
//! Sixty-seventh round 9). A handle's type carries its tileset,
//! `Map(set)`, or is `Asset(Map)`, a bare `map` of any tileset in a program
//! of several (map_types.rs). `tile_at`'s result and `settile`'s `tile` are
//! a kind of the handle's tileset, `Tile(set)`, read from the handle's type
//! with no flow analysis; through a bare `map` in a program of several
//! tilesets they are D-TILE-AT-TILESETS, today's checker's
//! (tile_handles.rs). And the map handles themselves: a map's name,
//! `Level.map` and the bare `map`.

use ldh_ir::ast::{BuiltinValue, Expr as Typed, ExprKind as TKind, Name, Origin, SceneId, Type};

use super::super::resolve::Res;
use super::super::tree::{Call, Expr, ExprKind};
use super::call_args::written_value;
use super::{Decls, Elab, Reported, Val};
use crate::map_types::{Shown, scene_shows};
use crate::symbols::Def;

const ANY_MAP: Type = Type::Asset(ldh_ir::ast::AssetKind::Map);

impl<'a> Decls<'a, '_> {
    /// The handle type of a map of tileset `set`, where known: `set.Map`;
    /// else the one tileset's, or a bare `map` of any (map_types.rs).
    pub fn map_handle(&self, set: Option<&str>) -> Type {
        self.ty(&self.syms.map_handle(set)).unwrap_or(ANY_MAP)
    }

    /// The type of map `name`'s declared name: its tileset's handle.
    pub fn map_named(&self, name: &str) -> Type {
        self.map_handle(self.map_sets.get(name).copied())
    }

    /// Two map handle types meeting (an array literal's elements): the one
    /// tileset's where both are, else a bare `map`; None where either is
    /// no map handle.
    pub fn map_meet(a: &Type, b: &Type) -> Option<Type> {
        let is_map = |t: &Type| matches!(t, Type::Map(_)) || *t == ANY_MAP;
        match (a, b) {
            (Type::Map(x), Type::Map(y)) if x == y => Some(a.clone()),
            _ if is_map(a) && is_map(b) => Some(ANY_MAP),
            _ => None,
        }
    }

    /// An untyped array literal's element type: `first`, the first typed
    /// element's, met with every typed element's where all are map handles.
    pub(super) fn elements_meet(first: Type, vals: &[Val]) -> Type {
        vals.iter()
            .try_fold(first.clone(), |m, v| match v {
                Val::Typed(e) => Self::map_meet(&m, &e.ty),
                _ => Some(m),
            })
            .unwrap_or(first)
    }

    /// Whether element `e` holds as element type `t`: the same type, or a
    /// map handle of one tileset where `t` is a bare `map`.
    pub(super) fn holds(t: &Type, e: &Typed) -> bool {
        e.ty == *t || Self::map_meet(t, &e.ty).as_ref() == Some(t)
    }
}

impl<'a> Elab<'a, '_> {
    /// D-UNKNOWN-NAME for each map whose `tiles NAME` names no tileset, and
    /// for each legend kind that is not its map's tileset's, and
    /// D-MEMBER-TWICE for each legend character written twice, as today's
    /// checker reports them (tiles.rs ▸ tiles_option_unknown,
    /// legend_kinds.rs).
    pub(super) fn map_tiles_options(&mut self) {
        let syms = self.decls.syms;
        for parse in self.files {
            for item in parse.file().items() {
                if item.kind != ldh_syntax::ast::ItemKind::Map || syms.refused(&item) {
                    continue;
                }
                if let Some(d) = crate::tiles::tiles_option_unknown(syms, parse, &item) {
                    self.report(d);
                }
                for d in crate::legend_kinds::legend_unknown(syms, parse, &item) {
                    self.report(d);
                }
                for d in crate::legend_kinds::legend_twice(parse, &item) {
                    self.report(d);
                }
            }
        }
    }

    /// The tile kind type of the map handle `c` passes as its first
    /// argument, read from the handle's type: a kind of its tileset. Typed
    /// quietly, as the argument is typed again where it is bound. None
    /// where the handle gives none: no map, or a bare `map` in a program of
    /// no tileset; Err for a bare `map` in a program of several,
    /// D-TILE-AT-TILESETS (today's checker's).
    pub(super) fn map_tile_type(&mut self, c: &Call<'a>) -> Result<Option<Type>, Reported> {
        let Some(m) = c.args.first().and_then(written_value) else {
            return Ok(None);
        };
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(m);
        self.quiet = quiet;
        match v {
            Val::Typed(Typed {
                ty: Type::Map(set), ..
            }) => Ok(Some(Type::Tile(set))),
            Val::Typed(Typed { ty, .. }) if ty == ANY_MAP && self.decls.syms.several_tilesets() => {
                Err(self.elsewhere(c.origin, "a bare map reaching tile_at or settile"))
            }
            _ => Ok(None),
        }
    }

    /// The type of scene `scene`'s map: the handle of what it can show,
    /// its `map NAME` or `map LETARRAY[i]`; any map where it has none.
    fn scene_map_type(&self, scene: &str) -> Type {
        let shown = self.files.iter().find_map(|p| {
            p.file()
                .items()
                .find(|i| {
                    i.kind == ldh_syntax::ast::ItemKind::Scene
                        && i.name().is_some_and(|n| n.text == scene)
                })
                .map(|i| scene_shows(&i))
        });
        match shown.flatten() {
            Some(Shown::Map(m)) => self.decls.map_named(m),
            Some(Shown::Element(arr)) => match self.global_named(arr) {
                Some((_, Type::Array(elem, _))) => *elem,
                _ => self.decls.map_handle(None),
            },
            None => self.decls.map_handle(None),
        }
    }

    /// `S.map`, scene `S`'s map (03 ▸ Naming a scene's field): a map
    /// handle, `SceneMap(S)`. Any other base stays a defect.
    #[inline(never)]
    pub(super) fn map_of(&mut self, e: &Expr<'a>, base: &Expr<'a>) -> Val {
        if let ExprKind::Name(n) = base.kind
            && let Some(&res @ Res::Item(Def::Scene)) = self.names.by_origin.get(&base.origin)
            && let Some(id) = self.decls.scenes.id(n)
        {
            self.resolved(base.origin, res);
            return Val::Typed(Typed {
                ty: self.scene_map_type(n),
                origin: e.origin,
                kind: TKind::SceneMap(SceneId(id)),
            });
        }
        let why = self.defect(e.origin, "not yet elaborated: a map".to_owned());
        Val::unknown(e.origin, why)
    }

    /// The bare `map`, the current scene's map (04 §7): inside a scene (or
    /// a test of one) that scene's handle, elsewhere any scene's.
    #[inline(never)]
    pub(super) fn scene_map(&mut self, origin: Origin) -> Val {
        let ty = match self.frame.owner {
            Some(ldh_ir::ast::Owner::Scene(id)) => {
                self.scene_map_type(self.decls.scenes.name(id.0))
            }
            _ => self.decls.map_handle(None),
        };
        Val::Typed(Typed {
            ty,
            origin,
            kind: TKind::Name(Name::Builtin(BuiltinValue::Map)),
        })
    }
}
