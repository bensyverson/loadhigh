//! The lossless concrete syntax tree: nodes over tokens, every byte of the
//! source in exactly one token, trivia included, so the tree reprints the
//! source exactly and `ldh fmt` and `ldh fix` can edit it in place.

use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

/// A node: a grammar rule's span of the source, as its children in order.
#[derive(Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    pub kind: NodeKind,
    /// The node's elements in source order, private to this crate: the
    /// cached `first` and `last` tokens below are computed from it when the
    /// builder closes the node, so a push, removal or reorder leaves them
    /// stale and silently wrong. Other crates read
    /// [`SyntaxNode::children`], the read-only view.
    pub(crate) children: Vec<SyntaxElement>,
    /// The first and last significant tokens under the node, which the
    /// builder records as it closes the node: every pass keys nodes by
    /// their range, so finding these by descent on each call would make a
    /// deep tree quadratic (03 ▸ Inference: checking is linear). Only the
    /// builder makes nodes; code that edits `children` in place must
    /// rebuild the tree through it, or these go stale.
    first: Option<Token>,
    last: Option<Token>,
}

// By hand, so the cached tokens stay out of the printed tree.
impl std::fmt::Debug for SyntaxNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyntaxNode")
            .field("kind", &self.kind)
            .field("children", &self.children)
            .finish()
    }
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

    /// The byte range of each `"…"` string literal under this node, quotes
    /// included: a `String` token, or a literal the parser split into
    /// quotes, text and holes, from its opening quote to its closing one.
    pub fn string_ranges(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut open = None;
        for t in self.tokens() {
            match t.kind {
                TokenKind::String => out.push((t.start, t.end())),
                TokenKind::Quote => match open.take() {
                    None => open = Some(t.start),
                    Some(start) => out.push((start, t.end())),
                },
                _ => {}
            }
        }
        out
    }

    /// The node's elements, tokens and child nodes, in source order.
    pub fn children(&self) -> &[SyntaxElement] {
        &self.children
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
    /// Recorded when the node was built, so this costs nothing.
    pub fn first_token(&self) -> Option<Token> {
        self.first
    }

    /// The last significant token, recorded as [`Self::first_token`] is.
    pub fn last_token(&self) -> Option<Token> {
        self.last
    }

    /// The source text the node covers, trivia included.
    /// A cost in the tree's depth, not its size: it was every token
    /// collected, which made a pass that names its item's text per
    /// diagnostic quadratic (optional_judge.rs, 2026-11-13).
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        match (self.edge_token(false), self.edge_token(true)) {
            (Some(a), Some(b)) => &source[a.start..b.end()],
            _ => "",
        }
    }

    /// The first token under this node in source order, trivia included,
    /// or the last when `last`; a child node with no token is passed over.
    fn edge_token(&self, last: bool) -> Option<Token> {
        let pick = |c: &SyntaxElement| match c {
            SyntaxElement::Token(t) => Some(*t),
            SyntaxElement::Node(n) => n.edge_token(last),
        };
        if last {
            self.children.iter().rev().find_map(pick)
        } else {
            self.children.iter().find_map(pick)
        }
    }

    fn new(kind: NodeKind, children: Vec<SyntaxElement>) -> SyntaxNode {
        SyntaxNode {
            kind,
            children,
            first: None,
            last: None,
        }
    }

    /// Records the first and last significant tokens from the children,
    /// whose own are recorded already: a cost in the number of children.
    fn seal(&mut self) {
        let of = |c: &SyntaxElement, last: bool| match c {
            SyntaxElement::Token(t) => significant(t).then_some(*t),
            SyntaxElement::Node(n) if last => n.last,
            SyntaxElement::Node(n) => n.first,
        };
        self.first = self.children.iter().find_map(|c| of(c, false));
        self.last = self.children.iter().rev().find_map(|c| of(c, true));
    }
}

/// A token a diagnostic or a range counts: not trivia, not an implied `;`.
fn significant(t: &Token) -> bool {
    !t.kind.is_trivia() && t.kind != TokenKind::Semi
}

/// How deep a tree may be, counted in nodes from the root: deeper, and the
/// recursive walks over it (`Debug`, `Clone`, drop, and every later pass)
/// could overflow the stack. tests/deep.rs has the measurement.
pub(crate) const MAX_DEPTH: usize = 1024;

/// Builds a tree from start/token/finish calls; a checkpoint lets the parser
/// wrap what it has already built in a new node (a binary expression around
/// its left operand). It tracks each subtree's height and keeps the tree
/// within [`MAX_DEPTH`].
#[derive(Default)]
pub(crate) struct Builder {
    stack: Vec<SyntaxNode>,
    /// For each open node, the height of each of its children (0 for a
    /// token), in step with its `children`.
    heights: Vec<Vec<usize>>,
}

/// A place in the open node to which [`Builder::start_at`] can return.
#[derive(Clone, Copy)]
pub(crate) struct Checkpoint {
    depth: usize,
    len: usize,
}

impl Builder {
    pub fn start(&mut self, kind: NodeKind) {
        self.stack.push(SyntaxNode::new(kind, Vec::new()));
        self.heights.push(Vec::new());
    }

    pub fn token(&mut self, token: Token) {
        self.top().children.push(SyntaxElement::Token(token));
        self.top_heights().push(0);
    }

    /// Closes the open node; false if, to keep the tree within
    /// [`MAX_DEPTH`], it was dissolved instead, its children joining its
    /// parent's.
    pub fn finish(&mut self) -> bool {
        let mut node = self.stack.pop().expect("an open node");
        let mut heights = self.heights.pop().expect("an open node");
        let h = height(&heights);
        if self.stack.len() + h > MAX_DEPTH {
            self.top().children.append(&mut node.children);
            self.top_heights().append(&mut heights);
            return false;
        }
        node.seal();
        self.top().children.push(SyntaxElement::Node(node));
        self.top_heights().push(h);
        true
    }

    /// The kinds of the open nodes, innermost first.
    pub fn open_kinds(&self) -> impl Iterator<Item = NodeKind> + '_ {
        self.stack.iter().rev().map(|n| n.kind)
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
        let heights = self.top_heights().split_off(cp.len);
        self.stack.push(SyntaxNode::new(kind, moved));
        self.heights.push(heights);
    }

    /// How deep, counted in nodes from the root, the tree would reach under
    /// a node opened at `cp` now.
    pub fn depth_if_wrapped(&self, cp: Checkpoint) -> usize {
        let wrapped = self
            .heights
            .last()
            .map_or(&[][..], |h| &h[cp.len.min(h.len())..]);
        self.stack.len() + height(wrapped)
    }

    /// The finished root; every node must be closed but it.
    pub fn into_root(mut self) -> SyntaxNode {
        assert_eq!(self.stack.len(), 1, "unclosed nodes");
        let mut root = self.stack.pop().expect("a root");
        root.seal();
        root
    }

    fn top(&mut self) -> &mut SyntaxNode {
        self.stack.last_mut().expect("an open node")
    }

    fn top_heights(&mut self) -> &mut Vec<usize> {
        self.heights.last_mut().expect("an open node")
    }
}

/// The height of a node whose children have these heights.
fn height(children: &[usize]) -> usize {
    1 + children.iter().copied().max().unwrap_or(0)
}
