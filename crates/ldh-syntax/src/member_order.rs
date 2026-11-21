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
        let mut first: Option<Member<'_>> = None;
        for m in item.members() {
            match m.kind {
                MemberKind::Handler | MemberKind::Statement if first.is_none() => first = Some(m),
                MemberKind::Field => {
                    if let Some(f) = first {
                        out.push(diagnostic(parse, f, m).with_item(named.clone()));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn diagnostic(parse: &Parse, first: Member<'_>, field: Member<'_>) -> Diagnostic {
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
    with_move(d, parse, first, field)
}

/// Moving a field above the first handler, or the script, changes no
/// value (rulings ▸ Hundred-twenty-first round 8): the fix deletes its
/// lines and inserts them at the start of the line `first` starts, where
/// each stands alone on its lines. Fields keep their order among
/// themselves; a second field moved to the same place waits for a second
/// `ldh fix`, since two insertions at one place conflict.
fn with_move(d: Diagnostic, parse: &Parse, first: Member<'_>, field: Member<'_>) -> Diagnostic {
    let src = parse.source();
    let lines_of = |m: Member<'_>| {
        let start = m.node.first_token()?.start;
        let end = m.node.last_token()?.end();
        let from = src[..start].rfind('\n').map_or(0, |i| i + 1);
        let to = src[end..].find('\n').map(|i| end + i + 1)?;
        let blank = |t: &str| t.trim().is_empty();
        (blank(&src[from..start]) && blank(&src[end..to]))
            .then_some((comments_above(src, from), to))
    };
    let (Some((at, _)), Some((from, to))) = (lines_of(first), lines_of(field)) else {
        return d;
    };
    let moved = &src[from..to];
    d.clone()
        .with_fix(parse.span(at, at), "", moved)
        .and_then(|d| d.with_fix(parse.span(from, to), moved, ""))
        .unwrap_or(d)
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
