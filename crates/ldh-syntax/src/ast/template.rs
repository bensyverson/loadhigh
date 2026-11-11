//! Typed views of a string literal's parts: its text, as written, and its
//! holes, each an expression with an optional format (02 ▸ Literals; 03 ▸
//! Templates; rulings ▸ Forty-second round 5).

use crate::syntax_kind::NodeKind;
use crate::token::TokenKind;

use super::Name;
use super::expr::{Expr, LitKind, Literal, exprs_of};
use super::node::{Element, Node, views};

views! {
    /// `{n:3}`: a hole of a string literal.
    Hole = Hole;
}

/// One part of a string literal, in order.
#[derive(Clone, Copy)]
pub enum TemplatePart<'a> {
    Text(TextPart<'a>),
    Hole(Hole<'a>),
}

/// A run of a string's text between its quotes and holes, as written:
/// escapes are not read (`\u{7B}` is six bytes here, `\{` two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextPart<'a> {
    pub text: &'a str,
    /// Its first byte in the file.
    pub start: usize,
}

impl<'a> Literal<'a> {
    /// A string literal's text and holes, in order; nothing for any other
    /// literal. A string with no hole is one text part (none if empty).
    pub fn parts(&self) -> impl Iterator<Item = TemplatePart<'a>> + 'a {
        let source = self.0.source;
        let string = self.kind() == LitKind::String;
        self.0
            .elements()
            .filter(move |_| string)
            .filter_map(move |e| match e {
                Element::Token(t) if t.kind == TokenKind::String => {
                    let text = t.text(source);
                    let body = text.strip_prefix('"').unwrap_or(text);
                    let body = body.strip_suffix('"').unwrap_or(body);
                    (!body.is_empty()).then_some(TemplatePart::Text(TextPart {
                        text: body,
                        start: t.start + 1,
                    }))
                }
                Element::Token(t) if t.kind == TokenKind::StringText => {
                    Some(TemplatePart::Text(TextPart {
                        text: t.text(source),
                        start: t.start,
                    }))
                }
                Element::Node(n) => Hole::cast(n).map(TemplatePart::Hole),
                Element::Token(_) => None,
            })
    }

    /// A string literal's holes, in order.
    pub fn holes(&self) -> impl Iterator<Item = Hole<'a>> + 'a {
        self.0
            .children()
            .filter(|n| n.kind() == NodeKind::Hole)
            .map(Hole)
    }
}

impl<'a> Hole<'a> {
    /// The expression; None where the hole is empty or did not parse.
    pub fn expr(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }

    /// The format after the `:`, as written (`03`, `fx`).
    pub fn format(&self) -> Option<Name<'a>> {
        let source = self.0.source;
        self.0
            .tokens()
            .find(|t| t.kind == TokenKind::HoleFormat)
            .map(|t| Name {
                text: t.text(source),
                token: t,
            })
    }
}
