//! The CST as a flat run of tokens, trivia included, each carrying what the
//! layout needs from its place in the tree: its parent's kind, the table
//! row and cell and the handler it sits in. A string literal with holes
//! and a whole `map` declaration each become one atomic token, so no rule
//! looks inside them (08: map literals untouched; a string is its text).

use ldh_syntax::{NodeKind, SyntaxElement, SyntaxNode, Token, TokenKind};

/// One token and its place in the tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tok<'a> {
    pub kind: TokenKind,
    /// The source text; an atomic token's may span lines.
    pub text: &'a str,
    /// The byte offset of its first byte.
    pub start: usize,
    pub parent: NodeKind,
    /// It is its parent's first significant token.
    pub first: bool,
    /// It starts a statement, a member, an item or a match arm: a node
    /// that starts at it sits in a list of them.
    pub starts_statement: bool,
    /// The table, row and cell it is in, by node number.
    pub table: Option<usize>,
    pub row: Option<usize>,
    pub cell: Option<usize>,
    /// The innermost handler it is in, by node number.
    pub handler: Option<usize>,
    /// A string literal with holes, or a whole `map` declaration: written
    /// as it stands.
    pub atomic: bool,
}

#[derive(Clone, Copy, Default)]
struct Context {
    table: Option<usize>,
    row: Option<usize>,
    cell: Option<usize>,
    handler: Option<usize>,
}

/// The tree's tokens in source order, with their places.
pub(crate) fn flatten<'a>(root: &SyntaxNode, source: &'a str) -> Vec<Tok<'a>> {
    let mut out = Vec::new();
    let mut next_id = 0;
    walk(
        root,
        source,
        false,
        Context::default(),
        &mut next_id,
        &mut out,
    );
    out
}

fn walk<'a>(
    node: &SyntaxNode,
    source: &'a str,
    starts: bool,
    mut cx: Context,
    next_id: &mut usize,
    out: &mut Vec<Tok<'a>>,
) {
    let id = *next_id;
    *next_id += 1;
    match node.kind {
        NodeKind::Table => cx.table = Some(id),
        NodeKind::Row => cx.row = Some(id),
        // A cell's own parts (`(.left)`) are the outer cell's.
        NodeKind::Cell if cx.cell.is_none() => cx.cell = Some(id),
        NodeKind::Handler => cx.handler = Some(id),
        _ => {}
    }
    let first = node.first_token().map(|t| t.start);
    let make = |t: &Token, atomic_end: Option<usize>| Tok {
        kind: t.kind,
        text: &source[t.start..atomic_end.unwrap_or(t.end())],
        start: t.start,
        parent: node.kind,
        first: Some(t.start) == first,
        // A word of its own in a list of statements (an asm routine's
        // `model`) starts one too.
        starts_statement: if Some(t.start) == first {
            starts
        } else {
            holds_statements(node.kind)
        },
        table: cx.table,
        row: cx.row,
        cell: cx.cell,
        handler: cx.handler,
        atomic: atomic_end.is_some(),
    };
    let atomic_end = atomic_span_end(node);
    if let Some(end) = atomic_end {
        // Leading and trailing trivia stay tokens of their own; everything
        // from the first significant token to the last is one.
        let start = first.expect("an atomic node has a first token");
        let mut emitted = false;
        for t in node.tokens() {
            if t.start < start || t.start >= end {
                out.push(make(&t, None));
            } else if !emitted {
                let mut tok = make(&t, Some(end));
                tok.first = true;
                tok.starts_statement = starts;
                if node.kind == NodeKind::Literal {
                    tok.kind = TokenKind::String;
                }
                out.push(tok);
                emitted = true;
            }
        }
        return;
    }
    for child in node.children() {
        match child {
            SyntaxElement::Node(n) => {
                let same_start = n.first_token().map(|t| t.start) == first;
                let n_starts = (starts && same_start) || holds_statements(node.kind);
                walk(n, source, n_starts, cx, next_id, out);
            }
            SyntaxElement::Token(t) => out.push(make(t, None)),
        }
    }
}

/// A node whose children are statements, members, items or match arms.
fn holds_statements(kind: NodeKind) -> bool {
    use NodeKind as N;
    matches!(
        kind,
        N::SourceFile
            | N::OwnerBody
            | N::Block
            | N::TestBlock
            | N::MatchStmt
            | N::Raster
            | N::Anims
            | N::AsmItem
            | N::AsmBody
    )
}

/// Where an atomic node's text ends: a `map` declaration, or a string
/// literal the parser split into quotes, text and holes. `None` for any
/// other node.
fn atomic_span_end(node: &SyntaxNode) -> Option<usize> {
    let quoted = node.kind == NodeKind::Literal
        && node
            .first_token()
            .is_some_and(|t| t.kind == TokenKind::Quote);
    if quoted || node.kind == NodeKind::Map {
        node.last_token().map(|t| t.end())
    } else {
        None
    }
}
