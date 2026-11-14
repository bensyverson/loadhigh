//! A raster's name indexed, `road[line]` (rulings ▸ Seventy-ninth round 1):
//! a raster's name is an ordinary top-level name, and a band holds no
//! values, so indexing it as a value or a place is D-TYPE-MISMATCH at the
//! name, worded as today's checker words it (raster.rs ▸ raster_indexed).
//! Any other value that is no array, ring or pool is refused the same way
//! (12 Revision 45).

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// D-TYPE-MISMATCH where `base`, indexed by `ix`, names a raster; the
    /// index is typed first, so a mistake inside it is reported as today's
    /// checker reports it. None for any other base.
    #[inline(never)]
    pub(super) fn raster_index(&mut self, base: &Expr<'a>, ix: &Expr<'a>) -> Option<Reported> {
        let ExprKind::Name(name) = base.kind else {
            return None;
        };
        let res = *self.names.by_origin.get(&base.origin)?;
        if res != Res::Item(Def::Raster) {
            return None;
        }
        self.resolved(base.origin, res);
        let _ = self.synth(ix);
        Some(self.raster_indexed(base.origin, name))
    }

    /// D-TYPE-MISMATCH at `at`, the base of an index, of type `ty`, a value
    /// that is no array, ring or pool (`k[1]`, `k: u8`), worded as a
    /// raster's name indexed reads (12 Revision 45). None for a type an
    /// index may yet reach by another rule: an optional (a chain, or a
    /// value to unwrap first), a pool parameter, an asset or a map handle,
    /// a tile's properties.
    #[inline(never)]
    pub(super) fn no_array_indexed(&mut self, at: Origin, ty: &Type) -> Option<Reported> {
        if matches!(
            ty,
            Type::Optional(_)
                | Type::Array(..)
                | Type::Ring(..)
                | Type::Pool(_)
                | Type::ProtocolPool(_)
                | Type::Asset(_)
                | Type::Map(_)
                | Type::TileProps
        ) {
            return None;
        }
        let got = self.decls.name(ty);
        let expr = self.text(at);
        let holes = [
            ("want", "an array"),
            ("place", "an index"),
            ("got", got.as_str()),
            ("expr", expr),
        ];
        let d = self
            .catalog(Code::TypeMismatch, at, &holes)
            .with_remedy(format!(
                "index an array, a ring or a pool; {expr} is a {got}"
            ));
        Some(self.report(d))
    }

    /// D-TYPE-MISMATCH at `at`, raster `name` indexed.
    pub(super) fn raster_indexed(&mut self, at: Origin, name: &str) -> Reported {
        let written = self.text(at).trim().to_owned();
        let holes = crate::raster::indexed_holes(name, &written);
        let holes: Vec<(&str, &str)> = holes.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let d = self
            .catalog(Code::TypeMismatch, at, &holes)
            .with_remedy(crate::raster::INDEXED_REMEDY);
        self.report(d)
    }
}
