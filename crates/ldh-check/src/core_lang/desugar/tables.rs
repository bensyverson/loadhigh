//! Tables, raster bands and a scene's settings: the declarations whose
//! parts are positions with an expected type (part 12 ▸ Positions: a table
//! cell, a raster band value, `map NAME[n]`). A cell is no expression in
//! the CST (a literal, a negated number, a name or path, `.member`, or
//! cells in parentheses), so it is made one here.

use ldh_ir::ast::{Hidden, Origin, Span, Sugar};
use ldh_syntax::ast::{Cell, Expr as SExpr, Item as CstItem, LitKind, Node, UnOp};
use ldh_syntax::{NodeKind, TokenKind};

use super::{Constant, Desugarer};
use crate::core_lang::stmt::{Band, ItemBody, Row, Setting};
use crate::core_lang::tree::{Expr, ExprKind, Ident};

/// The setting nodes of an owner body, in order.
const SETTINGS: [NodeKind; 6] = [
    NodeKind::MapDecl,
    NodeKind::HudDecl,
    NodeKind::MessagesDecl,
    NodeKind::SpritesDecl,
    NodeKind::VoicesDecl,
    NodeKind::RasterDecl,
];

impl<'a> Desugarer<'a, '_> {
    pub(super) fn table(&mut self, item: &CstItem<'a>, name: &str) -> ItemBody<'a> {
        self.label = format!("table {name}");
        let rows = item
            .table_rows()
            .into_iter()
            .map(|r| Row {
                name: row_label(r.0).map(Ident::of),
                cells: r.cells().map(|c| self.cell(c)).collect(),
                origin: self.at(r.0),
            })
            .collect();
        ItemBody::Table {
            columns: item.table_columns().into_iter().map(Ident::of).collect(),
            rows,
        }
    }

    /// The Core of cell `c`.
    fn cell(&mut self, c: Cell<'a>) -> Expr<'a> {
        let origin = self.at(c.0);
        if let Some(m) = c.member() {
            return Expr::new(ExprKind::Member(m.name().map(Ident::of)), self.at(m.0));
        }
        let inner: Vec<Cell<'a>> = c.cells().collect();
        if c.0
            .tokens()
            .next()
            .is_some_and(|t| t.kind == TokenKind::LParen)
        {
            return match inner.as_slice() {
                [one] => self.cell(*one),
                _ => Expr::new(
                    ExprKind::Tuple(inner.into_iter().map(|x| self.cell(x)).collect()),
                    origin,
                ),
            };
        }
        if let Some(p) = c.0.child(NodeKind::Path) {
            return self.cell_path(p);
        }
        // A string, a template whose holes are expressions (question 522).
        if let Some(lit) = c.0.child(NodeKind::Literal).and_then(SExpr::cast) {
            return self.expr(lit);
        }
        let mut tokens = c.0.tokens();
        let (first, second) = (tokens.next(), tokens.next());
        let text = c.0.text().trim();
        let kind = |k: TokenKind| match k {
            TokenKind::Int | TokenKind::Hex | TokenKind::Bin => Some(LitKind::Int),
            TokenKind::Fixed => Some(LitKind::Fixed),
            TokenKind::String | TokenKind::Quote | TokenKind::RawString => Some(LitKind::String),
            TokenKind::Char => Some(LitKind::Char),
            _ => None,
        };
        match (first.map(|t| t.kind), second.map(|t| t.kind)) {
            (Some(TokenKind::Minus), Some(k)) if kind(k).is_some() => {
                let lit = Expr::new(
                    ExprKind::Lit(kind(k).unwrap_or(LitKind::Int), text[1..].trim()),
                    self.hidden(c.0, Hidden::Copy),
                );
                Expr::new(ExprKind::Unary(UnOp::Neg, Box::new(lit)), origin)
            }
            (Some(k), None) if kind(k).is_some() => {
                Expr::new(ExprKind::Lit(kind(k).unwrap_or(LitKind::Int), text), origin)
            }
            (Some(TokenKind::Ident), None) => {
                let lit = match text {
                    "true" => LitKind::True,
                    "false" => LitKind::False,
                    "none" => LitKind::None,
                    "back" => LitKind::Back,
                    _ => return Expr::new(ExprKind::Missing, origin),
                };
                Expr::new(ExprKind::Lit(lit, text), origin)
            }
            _ => Expr::new(ExprKind::Missing, origin),
        }
    }

    /// A name or a path in a cell: a name read at the top level, an untyped
    /// top-level `let` its value as at any use, then each field read.
    fn cell_path(&mut self, p: Node<'a>) -> Expr<'a> {
        let words: Vec<_> = p.words().collect();
        let Some((first, rest)) = words.split_first() else {
            return Expr::new(ExprKind::Missing, self.at(p));
        };
        let base_origin = if rest.is_empty() {
            self.at(p)
        } else {
            self.hidden(p, Hidden::Copy)
        };
        let mut acc = match self.constants.get(first.text).copied() {
            _ if self.hides_constant(first.text, !rest.is_empty()) => {
                Expr::new(ExprKind::Name(first.text), base_origin)
            }
            Some(Constant::Folded(v)) => {
                Expr::new(ExprKind::Folded(v), base_origin.with_sugar(Sugar::Constant))
            }
            Some(Constant::Literal { value, negated }) => {
                let kind = ExprKind::Lit(value.kind(), value.text());
                let at = base_origin.with_sugar(Sugar::Constant);
                if negated {
                    let inner = self.hidden(p, Hidden::Copy).with_sugar(Sugar::Constant);
                    let lit = Box::new(Expr::new(kind, inner));
                    Expr::new(ExprKind::Unary(UnOp::Neg, lit), at)
                } else {
                    Expr::new(kind, at)
                }
            }
            None => Expr::new(ExprKind::Name(first.text), base_origin),
        };
        for (i, w) in rest.iter().enumerate() {
            let at = if i + 1 == rest.len() {
                self.at(p)
            } else {
                self.hidden(p, Hidden::Copy)
            };
            acc = Expr::new(ExprKind::Field(Box::new(acc), Ident::of(*w)), at);
        }
        acc
    }

    pub(super) fn raster(&mut self, item: &CstItem<'a>, name: &str) -> ItemBody<'a> {
        self.label = format!("raster {name}");
        let source = item.source_text();
        let node = Node::new(item.syntax(), source);
        let target: String = node
            .children()
            .find(|c| c.kind() == NodeKind::Path)
            .map_or(String::new(), |p| p.text().split_whitespace().collect());
        let bands = node
            .children()
            .filter(|c| c.kind() == NodeKind::Band)
            .map(|b| {
                let lines: Vec<(i64, Span)> = b
                    .tokens()
                    .filter(|t| t.kind == TokenKind::Int)
                    .take(2)
                    .filter_map(|t| {
                        let v = crate::expr::parse_int(t.text(source))?;
                        let start = t.start as u32;
                        let end = start + t.len as u32;
                        Some((v, Span { start, end }))
                    })
                    .collect();
                let ints: Vec<i64> = lines.iter().map(|(v, _)| *v).collect();
                let at = |i: usize| lines.get(i).map(|(_, s)| *s);
                let value = match b.children().find_map(SExpr::cast) {
                    Some(e) => self.expr(e),
                    None => self.missing(b),
                };
                Band {
                    from: ints.first().copied(),
                    to: ints.get(1).copied(),
                    lines_at: [at(0), at(1)],
                    value,
                    origin: self.at(b),
                }
            })
            .collect();
        ItemBody::Raster { target, bands }
    }

    /// A scene's settings, each read through its node, `map`'s map as an
    /// expression.
    pub(super) fn settings(&mut self, body: Node<'a>) -> Vec<Setting<'a>> {
        body.children()
            .filter(|c| SETTINGS.contains(&c.kind()))
            .map(|n| Setting {
                node: n,
                map: (n.kind() == NodeKind::MapDecl)
                    .then(|| self.map_expr(n))
                    .flatten(),
                origin: self.at(n),
            })
            .collect()
    }

    /// `map NAME` or `map NAME[n]` as the expression `NAME` or `NAME[n]`
    /// (the integrator's decision on leaf VQzw8m's report): the name is a
    /// token, not a CST expression, so it and the index read are hidden
    /// copies that write no side table.
    fn map_expr(&mut self, n: Node<'a>) -> Option<Expr<'a>> {
        let name = n.words().nth(1)?;
        let span = Span {
            start: name.token.start as u32,
            end: name.token.end() as u32,
        };
        let at = Origin::hidden(self.file, span, Hidden::Copy);
        let base = Expr::new(ExprKind::Name(name.text), at);
        Some(match n.children().find_map(SExpr::cast) {
            Some(e) => {
                let index = self.expr(e);
                let whole = self.hidden(n, Hidden::Copy);
                Expr::new(ExprKind::Index(Box::new(base), Box::new(index)), whole)
            }
            None => base,
        })
    }
}

/// A row's label, `SLIME:`: its first word, where a `:` follows it.
fn row_label(row: Node<'_>) -> Option<ldh_syntax::ast::Name<'_>> {
    let mut tokens = row.tokens();
    let (first, second) = (tokens.next()?, tokens.next()?);
    (first.kind == TokenKind::Ident && second.kind == TokenKind::Colon)
        .then(|| row.words().next())
        .flatten()
}
