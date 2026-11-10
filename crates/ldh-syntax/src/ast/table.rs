//! Typed views of a table: its row type, columns, rows and cells.

use crate::syntax_kind::NodeKind;

use super::expr::{ImplicitMember, TypeRef};
use super::node::{Node, views};
use super::{Item, ItemKind, Name};

views! {
    /// One row of a table: an optional label, then its cells.
    Row = Row;
    /// One cell of a row: a literal, a path, `.member`, or cells in
    /// parentheses.
    Cell = Cell;
}

impl<'a> Item<'a> {
    fn table_view(&self) -> Option<Node<'a>> {
        (self.kind == ItemKind::Table).then(|| Node::new(self.syntax(), self.source_text()))
    }

    /// A table's row type: `Foe` in `table foes: Foe (hp, facing)`.
    pub fn table_type(&self) -> Option<TypeRef<'a>> {
        self.table_view()?.child(NodeKind::Type).map(TypeRef)
    }

    /// A table's column names, in the header's order.
    pub fn table_columns(&self) -> Vec<Name<'a>> {
        // The item's own words are `table`, its name, then the columns; the
        // row type is a node of its own.
        self.table_view()
            .map(|n| n.words().skip(2).collect())
            .unwrap_or_default()
    }

    /// A table's rows, in order.
    pub fn table_rows(&self) -> Vec<Row<'a>> {
        self.table_view()
            .map(|n| n.children().filter_map(Row::cast).collect())
            .unwrap_or_default()
    }
}

impl<'a> Row<'a> {
    /// The row's cells, one per column.
    pub fn cells(self) -> impl Iterator<Item = Cell<'a>> + 'a {
        self.0.children().filter_map(Cell::cast)
    }
}

impl<'a> Cell<'a> {
    /// The member a `.member` cell names.
    pub fn member(self) -> Option<ImplicitMember<'a>> {
        self.0.child(NodeKind::ImplicitMember).map(ImplicitMember)
    }

    /// The cells inside a parenthesized cell; empty for any other.
    pub fn cells(self) -> impl Iterator<Item = Cell<'a>> + 'a {
        self.0.children().filter_map(Cell::cast)
    }
}
