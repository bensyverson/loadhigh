//! The untyped view every typed view wraps: a node and the source it reads.

use crate::cst::{SyntaxElement, SyntaxNode};
use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

use super::Name;

/// A node of the tree with its source: the handle every typed view holds.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    pub node: &'a SyntaxNode,
    pub source: &'a str,
}

impl<'a> Node<'a> {
    pub fn new(node: &'a SyntaxNode, source: &'a str) -> Self {
        Node { node, source }
    }

    pub fn kind(self) -> NodeKind {
        self.node.kind
    }

    /// The child nodes, error nodes left out.
    pub fn children(self) -> impl Iterator<Item = Node<'a>> + 'a {
        let source = self.source;
        self.node
            .nodes()
            .filter(|n| n.kind != NodeKind::Error)
            .map(move |n| Node::new(n, source))
    }

    /// The first child node of `kind`.
    pub fn child(self, kind: NodeKind) -> Option<Node<'a>> {
        self.children().find(|n| n.kind() == kind)
    }

    /// The node's own significant tokens (not its descendants').
    pub fn tokens(self) -> impl Iterator<Item = Token> + 'a {
        self.node.significant_tokens()
    }

    /// The node's own words, as names.
    pub fn words(self) -> impl Iterator<Item = Name<'a>> + 'a {
        let source = self.source;
        self.tokens()
            .filter(|t| t.kind == TokenKind::Ident)
            .map(move |t| Name {
                text: t.text(source),
                token: t,
            })
    }

    /// Whether one of the node's own tokens is `kind`.
    pub fn has_token(self, kind: TokenKind) -> bool {
        self.tokens().any(|t| t.kind == kind)
    }

    /// Whether one of the node's own words is `word`.
    pub fn has_word(self, word: &str) -> bool {
        self.words().any(|w| w.text == word)
    }

    /// The node's own children, tokens and nodes, in order, trivia left out.
    pub fn elements(self) -> impl Iterator<Item = Element<'a>> + 'a {
        let source = self.source;
        self.node.children.iter().filter_map(move |c| match c {
            SyntaxElement::Node(n) if n.kind != NodeKind::Error => {
                Some(Element::Node(Node::new(n, source)))
            }
            SyntaxElement::Token(t) if !t.kind.is_trivia() && t.kind != TokenKind::Semi => {
                Some(Element::Token(*t))
            }
            _ => None,
        })
    }

    /// The byte range of the node's significant text.
    pub fn range(self) -> (usize, usize) {
        let tokens = self.node.tokens();
        let significant = |t: &&Token| !t.kind.is_trivia() && t.kind != TokenKind::Semi;
        let start = tokens.iter().find(significant).map_or(0, |t| t.start);
        let end = tokens
            .iter()
            .rev()
            .find(significant)
            .map_or(start, |t| t.end());
        (start, end)
    }

    /// The node's significant text.
    pub fn text(self) -> &'a str {
        let (start, end) = self.range();
        &self.source[start..end]
    }
}

/// A significant child: a node or a token.
#[derive(Clone, Copy)]
pub enum Element<'a> {
    Node(Node<'a>),
    Token(Token),
}

/// Declares typed views: each a newtype over [`Node`] for one node kind.
macro_rules! views {
    ($($(#[$doc:meta])* $name:ident = $kind:ident;)*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy)]
            pub struct $name<'a>(pub Node<'a>);

            impl<'a> $name<'a> {
                pub fn cast(node: Node<'a>) -> Option<Self> {
                    (node.kind() == crate::syntax_kind::NodeKind::$kind).then_some($name(node))
                }

                pub fn syntax(self) -> Node<'a> {
                    self.0
                }
            }
        )*
    };
}
pub(crate) use views;
