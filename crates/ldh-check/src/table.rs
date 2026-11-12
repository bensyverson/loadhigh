//! Tables: each column's type is its field's in the row record, so a cell
//! written `.member` is typed by it (rulings ▸ Twenty-ninth round 1, open
//! question 40), as a construction's label types its argument. A column of
//! a union with a payload is D-TABLE-PAYLOAD-UNION, since a cell takes no
//! call (rulings ▸ Fortieth round 13).

use ldh_diag::Code;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Cell, Expr, Item};

use crate::check::{Checker, Owner};
use crate::mismatch::Repair;
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    pub fn table(&mut self, item: &Item<'a>, name: &str) {
        self.owner = Owner::Top;
        self.label = format!("table {name}");
        let record = item.table_type().map(|t| t.syntax().text());
        let fields = record.and_then(|r| self.syms.records.get(r).cloned());
        let mut columns: Vec<Ty> = Vec::new();
        let mut refused: Vec<bool> = Vec::new();
        for c in item.table_columns() {
            let ty = fields
                .iter()
                .flatten()
                .find(|f| f.name == c.text)
                .map_or(Ty::Unknown, |f| f.ty.clone());
            let payload = matches!(&ty, Ty::Union(u) if self.union_has_payload(u));
            if payload {
                let tytext = ty.to_string();
                self.report(
                    Code::TablePayloadUnion,
                    c.token.start,
                    c.token.end(),
                    &[("column", c.text), ("table", name), ("ty", &tytext)],
                );
            }
            columns.push(ty);
            refused.push(payload);
        }
        let names = item.table_columns();
        for row in item.table_rows() {
            for (i, cell) in row.cells().enumerate() {
                let quiet = refused.get(i).copied().unwrap_or(false);
                let want = columns.get(i).unwrap_or(&Ty::Unknown);
                self.cell(cell, want, quiet);
                if let Some(c) = names.get(i) {
                    self.typed_cell(cell, want, c.text, name);
                }
            }
        }
    }

    /// D-TYPE-MISMATCH where cell `cell` of column `column` of table
    /// `table`, which expects `want`, holds a value of another type: a
    /// literal or a top-level `let`'s name, through parentheses. A
    /// fixed-point one in an integer column is question 213's (rulings ▸
    /// Forty-seventh round 12), whose remedy for a literal is an integer;
    /// review rv37 F8 found a named `fx` constant and `(1.5)` unjudged,
    /// and a `bool` or `text` passed too.
    #[inline(never)]
    fn typed_cell(&mut self, cell: Cell<'a>, want: &Ty, column: &str, table: &str) {
        let Some((at, got)) = self.cell_type(cell) else {
            return;
        };
        let Some(repair) = self.mismatch(want, &got) else {
            return;
        };
        let text = at.text().trim();
        let (start, end) = at.range();
        let (want_text, place) = (want.to_string(), format!("column {column} of {table}"));
        let got_text = got.clone().defaulted().to_string();
        let remedy = match (repair, &got) {
            (Repair::Rounded(t), Ty::FixedLit) => crate::mismatch::literal_remedy(text, t),
            (Repair::Rounded(t), _) => {
                format!("write an integer, or declare {text} a {t}: a cell takes no round()")
            }
            _ => format!("write a value of {want_text}, or change the column's type"),
        };
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want_text),
                    ("place", &place),
                    ("got", &got_text),
                    ("expr", text),
                ],
            )
            .with_remedy(remedy);
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// The node and type of the value cell `cell` holds, where the cell is
    /// a literal, a negated number, or a top-level `let`'s bare name, read
    /// through one cell in parentheses; None for any other.
    fn cell_type(&self, cell: Cell<'a>) -> Option<(ldh_syntax::ast::Node<'a>, Ty)> {
        let inner: Vec<Cell<'a>> = cell.cells().collect();
        match inner.as_slice() {
            [one] => return self.cell_type(*one),
            [] => {}
            _ => return None,
        }
        let text = cell.0.text().trim();
        let mut kinds = cell.0.tokens().map(|k| k.kind);
        let ty = match (kinds.next(), kinds.next(), kinds.next()) {
            (Some(TokenKind::Fixed), None, _)
            | (Some(TokenKind::Minus), Some(TokenKind::Fixed), None) => Ty::FixedLit,
            (Some(TokenKind::Int), None, _)
            | (Some(TokenKind::Minus), Some(TokenKind::Int), None) => {
                Ty::IntLit(crate::expr::parse_int(text.trim_start_matches('-'))?)
            }
            (Some(TokenKind::String), None, _) => Ty::Text,
            _ if matches!(text, "true" | "false") => Ty::Bool,
            _ if self.syms.def(text) == Some(Def::Const) => self.const_type(text),
            _ => return None,
        };
        Some((cell.0, ty))
    }

    /// A cell where its column expects `want`. Only a `.member` reads it; a
    /// single parenthesized cell is the cell inside, and the parts of a
    /// tuple cell expect nothing this part knows. Where the column is
    /// refused (`quiet`), the member's missing payload says nothing more.
    fn cell(&mut self, cell: Cell<'a>, want: &Ty, quiet: bool) {
        if let Some(m) = cell.member() {
            if quiet {
                self.expr_quietly(Expr::Member(m), want);
            } else {
                self.expr_expecting(Expr::Member(m), want);
            }
            return;
        }
        let inner: Vec<Cell<'a>> = cell.cells().collect();
        let want = if inner.len() == 1 { want } else { &Ty::Unknown };
        for c in inner {
            self.cell(c, want, quiet);
        }
    }

    /// `r.hp = 3` where local `r` (named `name`) is a table's row: the
    /// write reaches the table, in ROM. A `let` or `var` that holds a row
    /// can hold a copy instead (question 330), so its remedy says how.
    #[inline(never)]
    pub(crate) fn row_local_write(
        &mut self,
        p: ldh_syntax::ast::Place<'a>,
        name: &str,
        l: &crate::check::Local,
    ) -> Ty {
        let text = p.0.text().trim();
        let (start, end) = p.0.range();
        let mut d = self.diagnostic(Code::RomWrite, start, end, &[("place", text)]);
        if let (Ty::Row(table, _), crate::check::LocalKind::Let | crate::check::LocalKind::Var) =
            (&l.ty, l.kind)
            && let Some(t) = self.syms.tables.get(table.as_str())
        {
            d = d.with_remedy(format!(
                "write var {name}: {} where {name} is declared, so it holds a copy of the row",
                t.row
            ));
        }
        crate::shadow::judge_site(&mut self.out.diags, d);
        let segs = p.segments();
        self.walk_segments(l.ty.clone(), &segs, text, start, false);
        Ty::Unknown
    }
}
