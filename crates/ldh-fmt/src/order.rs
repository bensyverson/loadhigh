//! D-ORDER: a field after a handler in an actor or scene. The formatter
//! never reorders members (handler order is semantic), so it reports the
//! field instead and writes nothing (08 ▸ `ldh fmt`).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::{NodeKind, Parse, SyntaxNode};

/// One D-ORDER per field that follows a handler, naming the first handler
/// before it.
pub(crate) fn check(parse: &Parse) -> Vec<Diagnostic> {
    let source = parse.source();
    let mut out = Vec::new();
    for owner in parse.root().descendants() {
        if !matches!(owner.kind, NodeKind::Actor | NodeKind::Scene) {
            continue;
        }
        // `actor Ball`: the keyword and the name, as other items are named.
        let item: Vec<&str> = owner
            .significant_tokens()
            .take(2)
            .map(|t| t.text(source))
            .collect();
        let item = item.join(" ");
        for body in owner.nodes().filter(|n| n.kind == NodeKind::OwnerBody) {
            let mut handler: Option<&SyntaxNode> = None;
            for member in body.nodes() {
                match member.kind {
                    NodeKind::Handler if handler.is_none() => handler = Some(member),
                    NodeKind::Field => {
                        if let Some(h) = handler {
                            out.push(diagnostic(parse, h, member).with_item(item.clone()));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn diagnostic(parse: &Parse, handler: &SyntaxNode, field: &SyntaxNode) -> Diagnostic {
    let source = parse.source();
    let trigger = handler
        .nodes()
        .find(|n| n.kind == NodeKind::Trigger)
        .map_or("", |t| t.text(source).trim());
    let trigger = trigger.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = field.first_token().map_or("", |t| t.text(source));
    let span_of = |n: &SyntaxNode| {
        let first = n.first_token().expect("a member has a token");
        let last = n.last_token().expect("a member has a token");
        parse.span(first.start, last.end())
    };
    let (h, f) = (span_of(handler), span_of(field));
    Diagnostic::from_catalog(
        Code::Order,
        f.clone(),
        &[
            ("first", &format!("handler {trigger}")),
            ("first_line", &h.line.to_string()),
            ("second", &format!("field {name}")),
            ("second_line", &f.line.to_string()),
        ],
    )
    .expect("D-ORDER's template takes these four")
}
