//! D-COUNT-RANGE: the literal tick counts 04 §7 bounds to 1–255, each
//! held in one byte and never 0: `goto X seamless fade N` (▸ Tile data
//! under `seamless`), `speed N` (▸ Fonts in text) and `animtiles … every
//! N` (▸ Background tile animation). A count written as an expression
//! (`speed s`) is not checked here; `cut fade N`, `fade in|out N`, a
//! handler's `every N` and `wait N` state no range, so they have none.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{GotoStmt, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse, Token, TokenKind};

use crate::expr::parse_int;

/// The smallest and largest count each form takes.
const MIN: i64 = 1;
const MAX: i64 = 255;

/// D-COUNT-RANGE for every bounded count in `files`.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        let mut found: Vec<(&str, Token, String)> = Vec::new();
        for item in parse.file().items() {
            let source = item.source_text();
            let keyword = item.item_words().first().map(|w| w.text);
            let label = item
                .name()
                .zip(keyword)
                .map(|(n, k)| format!("{k} {}", n.text));
            let root = Node::new(item.syntax(), source);
            if item.kind == ItemKind::Animtiles {
                let toks: Vec<Token> = root.tokens().collect();
                let every = toks.iter().position(|t| t.text(source) == "every");
                if let Some(t) = every.and_then(|i| toks.get(i + 1)) {
                    push(&mut found, "every", *t, source, &label);
                }
            }
            for d in root.node.descendants() {
                let n = Node::new(d, source);
                match d.kind {
                    NodeKind::GotoStmt => {
                        if let Some(g) = GotoStmt::cast(n).filter(|g| g.is_seamless())
                            && let Some(t) = g.fade_token()
                        {
                            push(&mut found, "seamless fade", t, source, &label);
                        }
                    }
                    NodeKind::Speed => {
                        if let Some(t) = lone_int(n) {
                            push(&mut found, "speed", t, source, &label);
                        }
                    }
                    _ => {}
                }
            }
        }
        for (form, t, label) in found {
            let span = parse.span(t.start, t.end());
            let (min, max) = (MIN.to_string(), MAX.to_string());
            let d = Diagnostic::from_catalog(
                Code::CountRange,
                span.clone(),
                &[
                    ("form", form),
                    ("value", t.text(parse.source())),
                    ("min", &min),
                    ("max", &max),
                ],
            )
            .expect("08's template, filled with its holes");
            let mut d = clamped(d, span, t.text(parse.source()), MIN, MAX);
            if !label.is_empty() {
                d = d.with_item(label);
            }
            out.push(d);
        }
    }
    out
}

/// `d` with the suggestion that clamps the integer literal `old` over
/// `span` to the nearest of `min` and `max` (a literal too large to read
/// clamps to `max`): another count, so a suggestion (diagnostics audit ▸
/// Part 1).
pub(crate) fn clamped(
    d: Diagnostic,
    span: ldh_diag::Span,
    old: &str,
    min: i64,
    max: i64,
) -> Diagnostic {
    let v = match parse_int(old) {
        Some(v) => v.clamp(min, max),
        None if !old.is_empty() && old.bytes().all(|b| b.is_ascii_digit() || b == b'_') => max,
        None => return d,
    };
    d.clone()
        .with_suggestion(span, old, v.to_string())
        .unwrap_or(d)
}

/// Whether `t` is an integer literal, in any base.
fn is_int(t: &Token) -> bool {
    matches!(t.kind, TokenKind::Int | TokenKind::Hex | TokenKind::Bin)
}

/// Records `t` under `form` when it is an integer out of 1–255.
fn push<'s>(
    found: &mut Vec<(&'s str, Token, String)>,
    form: &'s str,
    t: Token,
    source: &str,
    label: &Option<String>,
) {
    if !is_int(&t) {
        return;
    }
    let fits = parse_int(t.text(source)).is_some_and(|v| (MIN..=MAX).contains(&v));
    if !fits {
        found.push((form, t, label.clone().unwrap_or_default()));
    }
}

/// The speed clause's count where it is one integer literal, alone.
fn lone_int(speed: Node<'_>) -> Option<Token> {
    let toks: Vec<Token> = speed
        .node
        .descendants()
        .into_iter()
        .flat_map(|d| d.significant_tokens().collect::<Vec<_>>())
        .filter(|t| t.text(speed.source) != "speed")
        .collect();
    match toks.as_slice() {
        [t] if is_int(t) => Some(*t),
        _ => None,
    }
}
