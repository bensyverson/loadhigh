//! Indexes: the typed index `arr.Index` of a top-level array and a
//! table's row type `t.Row` (03 ▸ Arrays, Tables; rulings ▸ Forty-eighth
//! round 21 and 25), and a constant index outside its array, which is
//! D-LITERAL-RANGE at the index (rulings ▸ Forty-third round 5).
//!
//! An index is constant when it types as an integer literal: a literal, a
//! negated one, or an expression of literals the checker folds (`2 + 1`).
//! A top-level `let` is not followed. Any other index is the interpreter's
//! check (03 ▸ Arrays).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, IndexExpr, Name, TypeRef, TypeShape};

use crate::check::Checker;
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
    /// `rocks.Index` of a pool, whose standing as types is not settled;
    /// and `xs.Index` of a global whose type is not known yet (the first
    /// pass over the globals, or a type refused already), so one mistake
    /// draws one diagnostic.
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
    /// Forty-eighth round 25), or `foe_kinds.Row`, where `foe_kinds` is a
    /// table (rulings ▸ Forty-eighth round 21). The type `T` of a written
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

    /// The typed index of top-level array `arr`, if it has one.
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

    /// The length of top-level array `arr`, where it is an array of known
    /// length, the arrays that have a typed index.
    pub(crate) fn index_len(&self, arr: &str) -> Option<u32> {
        if !matches!(self.def(arr), Some(Def::Var | Def::Const)) {
            return None;
        }
        match self.global(arr)? {
            Ty::Array(_, Some(n)) => Some(*n),
            _ => None,
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// D-UNKNOWN-NAME for written type `t`, whose name `name` (at
    /// `start..end`) is not declared. `squad.Index` where `squad` is a field
    /// of the owner is named whole, with a remedy that says a typed index
    /// is of a top-level array (review rv18 F8; whether a field array has
    /// one is question 176, so it is not typed).
    pub(crate) fn undeclared_type_head(
        &mut self,
        t: TypeRef<'a>,
        name: &'a str,
        start: usize,
        end: usize,
    ) {
        let field_index = matches!(
            t.shape(),
            TypeShape::Named { path, .. }
                if path.len() == 2 && path[0].text == name && path[1].text == "Index"
        );
        let Some(field) = self.owner_field(name).filter(|_| field_index) else {
            self.report_undeclared(name, start, end);
            return;
        };
        // An array field's index is a plain integer by its length (rulings
        // ▸ Forty-eighth round 25).
        let int = match field {
            Ty::Array(_, Some(n)) => crate::array_types::index_int(n),
            _ => crate::ty::IntTy::U8,
        };
        let (start, end) = t.syntax().range();
        let written = t.syntax().text().trim_end_matches('?');
        let d = Diagnostic::from_catalog_also(
            Code::UnknownName,
            self.parse.span(start, end),
            &[("name", written)],
        )
        .expect("08's second wording for D-UNKNOWN-NAME")
        .with_remedy(format!(
            "a typed index is of a top-level array, and {name} is none: use {int}"
        ));
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// Types `base[index]`, refusing a constant index outside an array of
    /// known length. Out of line, so the expression walk's frame stays
    /// small (expr.rs ▸ MAX_EXPR_DEPTH).
    #[inline(never)]
    pub(crate) fn index_expr(&mut self, i: IndexExpr<'a>) -> Ty {
        if let Some(Expr::Name(n)) = i.base()
            && let Some(w) = n.name()
            && self.raster_indexed(n.0, w.text)
        {
            if let Some(ix) = i.index() {
                self.expr(ix);
            }
            return Ty::Unknown;
        }
        let base = i.base().map_or(Ty::Unknown, |b| self.expr(b));
        // A constant index outside the array, or one of no integer type, is
        // the elaborator's (D-LITERAL-RANGE, D-TYPE-MISMATCH).
        if let Some(ix) = i.index() {
            self.expr(ix);
        }
        if let Some(b) = i.base() {
            self.subscripted_optional(b, &base);
        }
        crate::optional_chain::subscript(i.base(), &base)
    }

    /// Types index `e` of a place (a constant outside the array is the
    /// elaborator's D-LITERAL-RANGE).
    #[inline(never)]
    pub(crate) fn place_index(&mut self, e: Expr<'a>) -> Ty {
        self.expr(e)
    }
}
