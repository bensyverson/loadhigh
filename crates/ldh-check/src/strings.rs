//! D-UNKNOWN-DECOMPOSED: each `"…"` literal's value, read as 02 ▸ Literals
//! reads it (its characters and escapes, and each hole the parser found
//! as one unit that is no character), composed by [`crate::nfc`]; the
//! first combining mark the table does not join is reported at the mark as
//! written, a character or its `\u{…}` escape. One per literal: the message
//! names one cluster, and the fix for one is the fix for the rest. A raw
//! `"""…"""` string holds a map or an asm body, never text drawn in a font,
//! so it is not normalized.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::{NodeKind, Parse};

use crate::nfc::{self, Unjoined};

/// The most characters of the string before the mark the message quotes.
const QUOTED: usize = 20;

/// A unit of a value: a character, or `None` for a hole or a named glyph,
/// with its byte range in the file.
type Unit = (Option<char>, (usize, usize));

/// D-UNKNOWN-DECOMPOSED for every string literal in `files`.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items() {
            let source = item.source_text();
            let label = item
                .name()
                .zip(item.item_words().first().map(|w| w.text))
                .map(|(n, k)| format!("{k} {}", n.text));
            // A literal with holes is split into quotes, text and holes in
            // the tree; its range is still the whole literal, and each hole
            // is found by where it starts.
            let holes: HashMap<usize, usize> = item
                .syntax()
                .descendants()
                .into_iter()
                .filter(|n| n.kind == NodeKind::Hole)
                .filter_map(|n| Some((n.first_token()?.start, n.last_token()?.end())))
                .collect();
            for (start, end) in item.syntax().string_ranges() {
                let composed = nfc::compose(units(source, start, end, &holes));
                let Some(first) = composed.unjoined.first() else {
                    continue;
                };
                let mut d = report(parse, source, start, first);
                if let Some(label) = &label {
                    d = d.with_item(label.clone());
                }
                out.push(d);
            }
        }
    }
    out
}

fn report(parse: &Parse, source: &str, start: usize, u: &Unjoined<(usize, usize)>) -> Diagnostic {
    let (mark_start, mark_end) = u.at;
    let before = &source[start + 1..mark_start];
    let count = before.chars().count();
    let string = if count > QUOTED {
        let tail: String = before.chars().skip(count - QUOTED).collect();
        format!("\"…{tail}…\"")
    } else {
        format!("\"{before}…\"")
    };
    let base = match u.before {
        None => "the string's start".to_owned(),
        Some((None, (s, e))) => source[s..e].to_owned(),
        Some((Some(c), _)) if c.is_control() || c.is_whitespace() => code_point(c),
        Some((Some(c), _)) => c.to_string(),
    };
    Diagnostic::from_catalog(
        Code::UnknownDecomposed,
        parse.span(mark_start, mark_end),
        &[
            ("string", &string),
            ("base", &base),
            ("mark", &code_point(u.mark)),
        ],
    )
    .expect("08's template, filled with its holes")
}

fn code_point(c: char) -> String {
    format!("U+{:04X}", c as u32)
}

/// The value of the literal at `start..end` in `source`, quotes included,
/// as units placed by their bytes in the file; `holes` gives the end of
/// each hole by its start. A brace that starts no hole is a character (a
/// string that is no template, or a hole the parser refused).
fn units(source: &str, start: usize, end: usize, holes: &HashMap<usize, usize>) -> Vec<Unit> {
    let text = &source[start..end];
    let bytes = text.as_bytes();
    // An unterminated literal has no closing quote to leave out.
    let stop = if text.len() >= 2 && text.ends_with('"') {
        text.len() - 1
    } else {
        text.len()
    };
    let mut out = Vec::new();
    let mut i = 1;
    while i < stop {
        let (unit, len) = match bytes[i] {
            b'\\' => escape(&text[i..stop]),
            b'{' => match holes.get(&(start + i)) {
                Some(&e) if e > start + i => (None, e - (start + i)),
                _ => (Some('{'), 1),
            },
            _ => {
                let c = text[i..].chars().next().expect("a character at a boundary");
                (Some(c), c.len_utf8())
            }
        };
        out.push((unit, (start + i, start + i + len)));
        i += len;
    }
    out
}

/// The escape at the start of `rest` and its length in bytes: a character,
/// or `None` for a named glyph (`\g{…}`), a code point that is no character
/// (D-LITERAL-RANGE's) or an escape that does not lex (D-SYNTAX's).
fn escape(rest: &str) -> (Option<char>, usize) {
    let b = rest.as_bytes();
    match b.get(1) {
        Some(b'"') => (Some('"'), 2),
        Some(b'\\') => (Some('\\'), 2),
        Some(b'n') => (Some('\n'), 2),
        Some(b'{') => (Some('{'), 2),
        Some(b'}') => (Some('}'), 2),
        Some(k @ (b'u' | b'g')) if b.get(2) == Some(&b'{') => {
            let body = b[3..]
                .iter()
                .position(|c| !(c.is_ascii_alphanumeric() || *c == b'_'))
                .unwrap_or(b.len() - 3);
            let closed = b.get(3 + body) == Some(&b'}');
            let len = 3 + body + usize::from(closed);
            let c = (*k == b'u' && closed)
                .then(|| u32::from_str_radix(&rest[3..3 + body], 16).ok())
                .flatten()
                .and_then(char::from_u32);
            (c, len)
        }
        Some(_) => {
            let width = rest[1..].chars().next().map_or(1, char::len_utf8);
            (None, 1 + width)
        }
        None => (None, 1),
    }
}
