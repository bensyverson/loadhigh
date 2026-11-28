//! D-ORDER (02 ▸ Notes on the grammar: owner bodies; 08): an actor's or a
//! scene's fields come before its handlers and its script. The order is
//! checked, not parsed, so the grammar stays LALR(1) and a misordering is
//! one diagnostic. Not one of [`crate::check`]'s structural checks, whose
//! errors stop the checker: `ldh check` reports it beside the program's
//! other errors (ldh-check's lib.rs), and `ldh fmt`, which never reorders
//! members (handler order is semantic), refuses the file with it.

use ldh_diag::{Code, Diagnostic};

use crate::Parse;
use crate::ast::{ItemKind, Member, MemberKind};
use crate::syntax_kind::NodeKind;

/// One D-ORDER per field of an actor or a scene that follows a handler or
/// a statement of its script, naming the first such member before it.
pub fn member_order(parse: &Parse) -> Vec<Diagnostic> {
    let source = parse.source();
    let mut out = Vec::new();
    for item in parse.file().items() {
        if !matches!(item.kind, ItemKind::Actor | ItemKind::Scene) {
            continue;
        }
        // `actor Ball`: the keyword and the name, as other items are named.
        let named: Vec<&str> = item
            .syntax()
            .significant_tokens()
            .take(2)
            .map(|t| t.text(source))
            .collect();
        let named = named.join(" ");
        let members = item.members();
        let mut first: Option<usize> = None;
        for (i, m) in members.iter().copied().enumerate() {
            match m.kind {
                MemberKind::Handler | MemberKind::Statement if first.is_none() => first = Some(i),
                MemberKind::Field => {
                    if let Some(f) = first {
                        let adjacent = members[f + 1..i]
                            .iter()
                            .all(|between| between.kind == MemberKind::Field);
                        let last = adjacent.then(|| {
                            members[f + 1..]
                                .iter()
                                .copied()
                                .take_while(|next| next.kind == MemberKind::Field)
                                .last()
                                .unwrap_or(m)
                        });
                        out.push(diagnostic(parse, members[f], m, last).with_item(named.clone()));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn diagnostic(
    parse: &Parse,
    first: Member<'_>,
    field: Member<'_>,
    last_adjacent: Option<Member<'_>>,
) -> Diagnostic {
    let source = parse.source();
    let span_of = |m: Member<'_>| {
        let first = m.node.first_token().expect("a member has a token");
        let last = m.node.last_token().expect("a member has a token");
        parse.span(first.start, last.end())
    };
    let what = match first.kind {
        MemberKind::Handler => {
            let trigger = first
                .node
                .nodes()
                .find(|n| n.kind == NodeKind::Trigger)
                .map_or("", |t| t.text(source).trim());
            let trigger = trigger.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("handler {trigger}")
        }
        _ => "the script".to_owned(),
    };
    let name = field.node.first_token().map_or("", |t| t.text(source));
    let (at, f) = (span_of(first), span_of(field));
    let d = Diagnostic::from_catalog(
        Code::Order,
        f.clone(),
        &[
            ("first", &what),
            ("first_line", &at.line.to_string()),
            ("second", &format!("field {name}")),
            ("second_line", &f.line.to_string()),
        ],
    )
    .expect("D-ORDER's template takes these four");
    with_move(d, parse, first, field, last_adjacent)
}

/// Move the first handler or script statement below an adjacent run of late
/// fields. Every field in the run gets the same edits, so one fix moves the
/// statement once and leaves the fields in their written order. If another
/// handler or statement intervenes, move the field above `first` instead:
/// moving `first` below the field would reorder executable members.
fn with_move(
    d: Diagnostic,
    parse: &Parse,
    first: Member<'_>,
    field: Member<'_>,
    last_adjacent: Option<Member<'_>>,
) -> Diagnostic {
    let src = parse.source();
    if let Some(last) = last_adjacent {
        let (Some((from, to)), Some((_, after))) = (lines_of(src, first), lines_of(src, last))
        else {
            return d;
        };
        let moved = &src[from..to];
        return d
            .clone()
            .with_fix(parse.span(from, to), moved, "")
            .and_then(|d| d.with_fix(parse.span(after, after), "", moved))
            .unwrap_or(d);
    }
    let (Some((at, _)), Some((from, to))) = (lines_of(src, first), lines_of(src, field)) else {
        return d;
    };
    let moved = &src[from..to];
    d.clone()
        .with_fix(parse.span(at, at), "", moved)
        .and_then(|d| d.with_fix(parse.span(from, to), moved, ""))
        .unwrap_or(d)
}

/// The whole lines a member stands on, including the comments directly
/// above it; `None` when it shares a line with another member.
fn lines_of(src: &str, m: Member<'_>) -> Option<(usize, usize)> {
    let start = m.node.first_token()?.start;
    let end = m.node.last_token()?.end();
    let from = src[..start].rfind('\n').map_or(0, |i| i + 1);
    let to = src[end..].find('\n').map(|i| end + i + 1)?;
    let blank = |t: &str| t.trim().is_empty();
    (blank(&src[from..start]) && blank(&src[end..to])).then_some((comments_above(src, from), to))
}

/// Where the `//` comment lines directly above the line starting at `from`
/// begin (`from` where none): a comment travels with the member it sits on.
fn comments_above(src: &str, mut from: usize) -> usize {
    while from > 0 {
        let prev = src[..from - 1].rfind('\n').map_or(0, |i| i + 1);
        if !src[prev..from].trim_start().starts_with("//") {
            break;
        }
        from = prev;
    }
    from
}
