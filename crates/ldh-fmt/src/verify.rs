//! The formatter's check on itself: its output must parse with no error to
//! the same tree, node for node, the same significant tokens (less the
//! trailing commas it drops) and the same comments. A difference is a bug
//! in the formatter, and nothing is written.

use ldh_syntax::{Parse, SyntaxElement, SyntaxNode, TokenKind};

/// `Err` with what differs when `text` does not say what `before` says.
pub(crate) fn verify(before: &Parse, text: &str) -> Result<(), String> {
    let after = ldh_syntax::parse(before.file_name(), text);
    if let Some(e) = after.errors().first() {
        return Err(format!(
            "the output does not parse: {}:{}: {}",
            e.primary.line, e.primary.col, e.message
        ));
    }
    if kinds(before.root()) != kinds(after.root()) {
        return Err("the output parses to another tree".into());
    }
    let (a, b) = (tokens(before), tokens(&after));
    if a != b {
        let at = a
            .iter()
            .zip(&b)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(b.len()));
        return Err(format!(
            "the output's tokens differ at the {}th: {:?} became {:?}",
            at + 1,
            a.get(at),
            b.get(at)
        ));
    }
    if comments(before) != comments(&after) {
        return Err("the output's comments differ".into());
    }
    Ok(())
}

/// The tree's node kinds in preorder, with their depths.
fn kinds(root: &SyntaxNode) -> Vec<(usize, ldh_syntax::NodeKind)> {
    let mut out = Vec::new();
    let mut stack = vec![(root, 0usize)];
    while let Some((n, depth)) = stack.pop() {
        out.push((depth, n.kind));
        let children: Vec<&SyntaxNode> = n.nodes().collect();
        for c in children.into_iter().rev() {
            stack.push((c, depth + 1));
        }
    }
    out
}

/// The significant tokens' kinds and texts, without a comma that just
/// precedes a closing bracket.
fn tokens(parse: &Parse) -> Vec<(TokenKind, String)> {
    let source = parse.source();
    let all: Vec<(TokenKind, String)> = parse
        .root()
        .tokens()
        .into_iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != TokenKind::Semi)
        .map(|t| (t.kind, t.text(source).to_owned()))
        .collect();
    let closes =
        |k: TokenKind| matches!(k, TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace);
    all.iter()
        .enumerate()
        .filter(|(i, (k, _))| {
            !(*k == TokenKind::Comma && all.get(i + 1).is_some_and(|(n, _)| closes(*n)))
        })
        .map(|(_, t)| t.clone())
        .collect()
}

fn comments(parse: &Parse) -> Vec<String> {
    let source = parse.source();
    let mut out = Vec::new();
    collect_comments(parse.root(), source, &mut out);
    out
}

fn collect_comments(node: &SyntaxNode, source: &str, out: &mut Vec<String>) {
    for c in node.children() {
        match c {
            SyntaxElement::Node(n) => collect_comments(n, source, out),
            SyntaxElement::Token(t) if t.kind == TokenKind::Comment => {
                out.push(t.text(source).trim_end().to_owned());
            }
            SyntaxElement::Token(_) => {}
        }
    }
}
