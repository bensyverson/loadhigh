//! Typed views of a sprite's frames, parts and animations, and of a `goto`
//! (rulings ▸ Thirty-seventh round 1 to 3; 04 §7 ▸ Tile data under
//! `seamless` and ▸ Sprite parts).

use crate::syntax_kind::NodeKind;
use crate::token::TokenKind;

use super::node::{Node, views};
use super::{Item, Name};

views! {
    /// `part hat from "hats.png" (bare, wide)`, one part of a sprite.
    SpritePart = SpritePart;
    /// `goto Options seamless fade 4`.
    GotoStmt = GotoStmt;
}

/// The words of `n` after its first `(`: a parenthesized name list's names.
fn names_in_parens(n: Node<'_>) -> Vec<Name<'_>> {
    let source = n.source;
    n.tokens()
        .skip_while(|t| t.kind != TokenKind::LParen)
        .filter(|t| t.kind == TokenKind::Ident)
        .map(|t| Name {
            text: t.text(source),
            token: t,
        })
        .collect()
}

impl<'a> SpritePart<'a> {
    /// The part's name, the word after `part`.
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    /// The text of its sheet's file, quotes included; None for the first
    /// part, whose variants are the rows of the sprite's own sheet.
    pub fn file(&self) -> Option<&'a str> {
        let source = self.0.source;
        self.0
            .tokens()
            .find(|t| t.kind == TokenKind::String)
            .map(|t| t.text(source))
    }

    /// The variants, in order.
    pub fn variants(&self) -> Vec<Name<'a>> {
        names_in_parens(self.0)
    }
}

impl<'a> GotoStmt<'a> {
    /// The scene it changes to.
    pub fn target(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn is_seamless(&self) -> bool {
        self.0.has_word("seamless")
    }

    /// The `fade` count's value (u64::MAX when no u64 holds it); None
    /// without `fade`. Its range is ldh-check's (D-LITERAL-RANGE).
    pub fn fade(&self) -> Option<u64> {
        let source = self.0.source;
        let t = self.0.tokens().find(|t| t.kind == TokenKind::Int)?;
        Some(t.text(source).parse().unwrap_or(u64::MAX))
    }

    /// The `fade` count's token, for a diagnostic's position.
    pub fn fade_token(&self) -> Option<crate::token::Token> {
        self.0.tokens().find(|t| t.kind == TokenKind::Int)
    }
}

impl<'a> Item<'a> {
    fn sprite_node(&self) -> Option<Node<'a>> {
        (self.kind == super::ItemKind::Sprite).then(|| Node::new(self.node, self.source))
    }

    /// A `sprite` item's frames, in order; empty for other items.
    pub fn sprite_frames(&self) -> Vec<Name<'a>> {
        self.sprite_node().map(names_in_parens).unwrap_or_default()
    }

    /// A `sprite` item's parts, in order.
    pub fn sprite_parts(&self) -> Vec<SpritePart<'a>> {
        self.sprite_node()
            .map(|n| n.children().filter_map(SpritePart::cast).collect())
            .unwrap_or_default()
    }

    /// The names of a `sprite` item's animations, in order.
    pub fn sprite_anims(&self) -> Vec<Name<'a>> {
        let Some(anims) = self.sprite_node().and_then(|n| n.child(NodeKind::Anims)) else {
            return Vec::new();
        };
        anims
            .children()
            .filter(|n| n.kind() == NodeKind::AnimDef)
            .filter_map(|n| n.words().next())
            .collect()
    }
}
