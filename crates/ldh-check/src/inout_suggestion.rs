//! D-PARAM-READONLY's suggestion (diagnostics audit ▸ Part 1): `inout`
//! on the parameter a proc writes and `&` at each call's argument, so the
//! callers see the writes. Given only where every call is one this reads:
//! a call by the proc's bare name whose argument at the parameter's place
//! is a plain place, written positionally and without `&`.

use ldh_syntax::ast::{CallExpr, CallStmt, Node};
use ldh_syntax::{NodeKind, Parse, TokenKind};

/// One insertion: the file's index among `files`, the byte, the text.
pub(crate) type Insert = (usize, usize, &'static str);

/// Whether `s` is a place: names joined by dots.
fn place(s: &str) -> bool {
    s.split('.').all(|w| {
        let mut b = w.bytes();
        b.next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
            && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
    })
}

/// The insertions for proc `callable`'s parameter `param` across `files`,
/// or None where a declaration or a call is not one this reads.
pub(crate) fn edits(files: &[Parse], callable: &str, param: &str) -> Option<Vec<Insert>> {
    let mut out = Vec::new();
    let mut index = None;
    for (f, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            let is_proc = item.item_words().first().map(|w| w.text) == Some("proc");
            if item.name().map(|n| n.text) != Some(callable) {
                continue;
            }
            if !is_proc || index.is_some() {
                return None;
            }
            let root = Node::new(item.syntax(), item.source_text());
            let params: Vec<Node<'_>> = root
                .node
                .descendants()
                .into_iter()
                .filter(|d| d.kind == NodeKind::Param)
                .map(|d| Node::new(d, root.source))
                .collect();
            let i = params.iter().position(|p| {
                p.tokens()
                    .find(|t| t.kind == TokenKind::Ident)
                    .map(|t| t.text(p.source))
                    == Some(param)
            })?;
            if !params[i].text().starts_with(param) {
                return None;
            }
            index = Some(i);
            out.push((f, params[i].range().0, "inout "));
        }
    }
    let i = index?;
    for (f, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            let root = Node::new(item.syntax(), item.source_text());
            for d in root.node.descendants() {
                let n = Node::new(d, root.source);
                let (callee, args) = if let Some(c) = CallExpr::cast(n) {
                    (
                        c.callee().map(|e| e.syntax().text()),
                        c.args().collect::<Vec<_>>(),
                    )
                } else if let Some(c) = CallStmt::cast(n) {
                    (
                        c.callee().map(|p| p.syntax().text()),
                        c.args().collect::<Vec<_>>(),
                    )
                } else {
                    continue;
                };
                let Some(callee) = callee else { continue };
                if callee.ends_with(&format!(".{callable}")) {
                    return None;
                }
                if callee != callable {
                    continue;
                }
                if args.iter().any(|a| a.label().is_some()) {
                    return None;
                }
                let arg = args.get(i)?;
                let value = arg.value()?;
                if arg.is_ref() || !place(value.syntax().text()) {
                    return None;
                }
                out.push((f, value.syntax().range().0, "&"));
            }
        }
    }
    Some(out)
}
