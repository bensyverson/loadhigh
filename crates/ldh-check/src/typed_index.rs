//! Indexes: the typed index `arr.Index` of a top-level array, `tb.Index`
//! of a table and `rocks.Index` of a pool, and a table's row type `t.Row`
//! (03 ▸ Arrays, Tables; rulings ▸ Forty-eighth round 21 and 25,
//! Eighty-third round 3), and a constant index outside its array, which
//! is D-LITERAL-RANGE at the index (rulings ▸ Forty-third round 5).
//!
//! An index is constant when it types as an integer literal: a literal, a
//! negated one, or an expression of literals the checker folds (`2 + 1`).
//! A top-level `let` is not followed. Any other index is the interpreter's
//! check (03 ▸ Arrays).

use ldh_syntax::ast::{Name, TypeRef, TypeShape};

use crate::symbols::{Def, Symbols};
use crate::ty::Ty;

/// D-LITERAL-RANGE's remedy for an index, which the catalog's (`use px`)
/// does not fit.
pub(crate) fn remedy(len: u32) -> String {
    match len {
        0 => "the array has no elements to index".to_owned(),
        n => format!("use an index from 0 to {}, or lengthen the array", n - 1),
    }
}

impl Symbols<'_> {
    /// Whether dotted type `path`, whose head is declared as `def` and
    /// which is no typed index, row, map handle or tile kind, is left
    /// Unknown unreported (symbols.rs ▸ resolve_type gives D-UNKNOWN-NAME
    /// otherwise; review rv64a F5): a member of a module ldh-std does not
    /// embed, whose members are not known; `tb.Index` of a table or
    /// `rocks.Index` of a pool whose length is not known (a capacity
    /// refused already); and `xs.Index` of a global whose type is not
    /// known yet (the first pass over the globals, or a type refused
    /// already), so one mistake draws one diagnostic.
    pub(crate) fn untyped_member(&self, def: Def, path: &[Name<'_>]) -> bool {
        let index = matches!(path, [_, m] if m.text == "Index");
        match def {
            Def::Module | Def::Imported => true,
            Def::Table | Def::Pool => index,
            Def::Var | Def::Const => {
                index
                    && matches!(
                        path.first().and_then(|h| self.global(h.text)),
                        None | Some(Ty::Unknown | Ty::Array(_, None))
                    )
            }
            _ => false,
        }
    }

    /// `foes.Index`, where `foes` is a top-level array of known length (03
    /// ▸ Arrays: every one has one, whatever its elements; rulings ▸
    /// Forty-eighth round 25), a table or a pool of known capacity
    /// (rulings ▸ Eighty-third round 3), or `foe_kinds.Row`, where
    /// `foe_kinds` is a table (rulings ▸ Forty-eighth round 21). The type `T` of a written
    /// `T?` too, which resolve_type then refuses as a value's optional,
    /// D-OPTIONAL-VALUE (review rv58 F5: `cave.Map?` was Unknown's
    /// optional, unjudged).
    pub(crate) fn typed_index(&self, t: TypeRef<'_>) -> Option<Ty> {
        let TypeShape::Named { path, .. } = t.shape() else {
            return None;
        };
        let [arr, index] = path.as_slice() else {
            return None;
        };
        match index.text {
            "Index" => self.index_of(arr.text),
            "Row" => self.row_of(arr.text),
            // A handle of one tileset's maps (map_types.rs).
            "Map" => self.tileset_map(arr.text),
            // A kind of the tileset (03 ▸ Tile kinds and frames).
            "Tile" => self
                .tileset_map(arr.text)
                .map(|_| Ty::Tile(arr.text.to_owned())),
            _ => None,
        }
    }

    /// The typed index of top-level array, table or pool `arr`, if it has
    /// one: today's `Ty::Index` names its collection, which a top-level
    /// name declares once.
    pub(crate) fn index_of(&self, arr: &str) -> Option<Ty> {
        let len = self.index_len(arr)?;
        Some(Ty::Index(
            arr.to_owned(),
            crate::array_types::index_int(len),
        ))
    }

    /// The row type of table `table`, if it is one.
    pub(crate) fn row_of(&self, table: &str) -> Option<Ty> {
        if self.def(table) != Some(Def::Table) {
            return None;
        }
        let rows = self.tables.get(table)?.rows.unwrap_or(0);
        Some(Ty::Row(
            table.to_owned(),
            crate::array_types::index_int(rows),
        ))
    }

    /// How many values the typed index of `arr` has: a top-level array's
    /// known length, a table's rows or a pool's capacity.
    pub(crate) fn index_len(&self, arr: &str) -> Option<u32> {
        match self.def(arr)? {
            Def::Var | Def::Const => match self.global(arr)? {
                Ty::Array(_, Some(n)) => Some(*n),
                _ => None,
            },
            Def::Table => self.tables.get(arr)?.rows,
            Def::Pool => self.pools.get(arr)?.capacity,
            _ => None,
        }
    }
}
