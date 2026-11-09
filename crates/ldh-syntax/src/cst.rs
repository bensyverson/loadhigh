//! The lossless concrete syntax tree: nodes over tokens, every byte of the
//! source in exactly one token, trivia included, so the tree reprints the
//! source exactly and `ldh fmt` and `ldh fix` can edit it in place.

use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

/// A node: a grammar rule's span of the source, as its children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    pub kind: NodeKind,
    pub children: Vec<SyntaxElement>,
}

/// A child of a node: another node or a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxElement {
    Node(SyntaxNode),
    Token(Token),
}

impl SyntaxNode {
    /// Every token under this node, in source order.
    pub fn tokens(&self) -> Vec<Token> {
        let mut out = Vec::new();
        self.collect_tokens(&mut out);
        out
    }

    fn collect_tokens(&self, out: &mut Vec<Token>) {
        for child in &self.children {
            match child {
                SyntaxElement::Node(n) => n.collect_tokens(out),
                SyntaxElement::Token(t) => out.push(*t),
            }
        }
    }

    /// The node's child nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &SyntaxNode> {
        self.children.iter().filter_map(|c| match c {
            SyntaxElement::Node(n) => Some(n),
            SyntaxElement::Token(_) => None,
        })
    }

    /// The node's own tokens that are not trivia.
    pub fn significant_tokens(&self) -> impl Iterator<Item = Token> + '_ {
        self.children.iter().filter_map(|c| match c {
            SyntaxElement::Token(t) if !t.kind.is_trivia() && t.kind != TokenKind::Semi => Some(*t),
            _ => None,
        })
    }

    /// Every node in this subtree, this one first, depth first.
    pub fn descendants(&self) -> Vec<&SyntaxNode> {
        let mut out = Vec::new();
        self.collect_nodes(&mut out);
        out
    }

    fn collect_nodes<'a>(&'a self, out: &mut Vec<&'a SyntaxNode>) {
        out.push(self);
        for n in self.nodes() {
            n.collect_nodes(out);
        }
    }

    /// The first significant token: where the node starts for a diagnostic.
    pub fn first_token(&self) -> Option<Token> {
        self.tokens()
            .into_iter()
            .find(|t| !t.kind.is_trivia() && t.kind != TokenKind::Semi)
    }

    /// The source text the node covers, trivia included.
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        let tokens = self.tokens();
        match (tokens.first(), tokens.last()) {
            (Some(a), Some(b)) => &source[a.start..b.end()],
            _ => "",
        }
    }
}

/// Builds a tree from start/token/finish calls; a checkpoint lets the parser
/// wrap what it has already built in a new node (a binary expression around
/// its left operand).
#[derive(Default)]
pub(crate) struct Builder {
    stack: Vec<SyntaxNode>,
}

/// A place in the open node to which [`Builder::start_at`] can return.
#[derive(Clone, Copy)]
pub(crate) struct Checkpoint {
    depth: usize,
    len: usize,
}

impl Builder {
    pub fn start(&mut self, kind: NodeKind) {
        self.stack.push(SyntaxNode {
            kind,
            children: Vec::new(),
        });
    }

    pub fn token(&mut self, token: Token) {
        self.top().children.push(SyntaxElement::Token(token));
    }

    pub fn finish(&mut self) {
        let node = self.stack.pop().expect("an open node");
        self.top().children.push(SyntaxElement::Node(node));
    }

    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            depth: self.stack.len(),
            len: self.stack.last().map_or(0, |n| n.children.len()),
        }
    }

    /// Opens a node holding everything built since `cp` in the node that
    /// was open then.
    pub fn start_at(&mut self, cp: Checkpoint, kind: NodeKind) {
        assert_eq!(cp.depth, self.stack.len(), "a checkpoint in another node");
        let moved = self.top().children.split_off(cp.len);
        self.stack.push(SyntaxNode {
            kind,
            children: moved,
        });
    }

    /// The finished root; every node must be closed but it.
    pub fn into_root(mut self) -> SyntaxNode {
        assert_eq!(self.stack.len(), 1, "unclosed nodes");
        self.stack.pop().expect("a root")
    }

    fn top(&mut self) -> &mut SyntaxNode {
        self.stack.last_mut().expect("an open node")
    }
}
