//! The hole grammar's outline: where a string literal's holes are, read
//! from its text (02 ▸ Literals: "a second small grammar applied to the
//! string's text"). Escapes are read first, so `\{` and `\u{7B}` are text,
//! never a hole, and an escaped brace inside a hole neither opens nor
//! closes a bracket there. A hole runs from `{` to the `}` that matches
//! it, so an `if` expression's braces stand inside one; its format starts
//! at the first `:` outside any bracket. The parser (parser/template.rs)
//! parses what lies between with the ordinary expression parser.
//! ldh_grammar_check's `template_pieces` reads a literal the same way.

/// A piece of a string literal's body, by byte offsets into the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Text as written, `start..end`.
    Text(usize, usize),
    /// `{expr}` or `{expr:format}`: the `{`, the format's `:`, the `}`.
    Hole {
        open: usize,
        colon: Option<usize>,
        close: usize,
    },
    /// A `{` that no `}` closes before the closing quote at `end`.
    Unclosed { open: usize, end: usize },
    /// A `}` that closes no hole.
    Stray(usize),
}

/// The pieces of the body `src[start..end]` of a string literal that
/// lexed (so each escape in it is whole).
pub(crate) fn pieces(src: &str, start: usize, end: usize) -> Vec<Piece> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut text = start;
    let mut i = start;
    let flush = |out: &mut Vec<Piece>, from: usize, to: usize| {
        if from < to {
            out.push(Piece::Text(from, to));
        }
    };
    while i < end {
        match b[i] {
            b'\\' => i = escape_end(b, i, end),
            b'{' => {
                flush(&mut out, text, i);
                match matching_close(b, i, end) {
                    Some(close) => {
                        out.push(Piece::Hole {
                            open: i,
                            colon: format_colon(b, i + 1, close),
                            close,
                        });
                        i = close + 1;
                    }
                    None => {
                        out.push(Piece::Unclosed { open: i, end });
                        i = end;
                    }
                }
                text = i;
            }
            b'}' => {
                flush(&mut out, text, i);
                out.push(Piece::Stray(i));
                i += 1;
                text = i;
            }
            _ => i += 1,
        }
    }
    flush(&mut out, text, end);
    out
}

/// Past the escape at the backslash at `i`: `\u{…}` and `\g{…}` run to
/// their brace, the others (`\{` and `\}` among them) are two bytes.
fn escape_end(b: &[u8], i: usize, end: usize) -> usize {
    let braced = matches!(b.get(i + 1), Some(b'u' | b'g')) && b.get(i + 2) == Some(&b'{');
    if braced && let Some(close) = b[i + 3..end].iter().position(|&c| c == b'}') {
        return i + 3 + close + 1;
    }
    (i + 2).min(end)
}

/// The `}` that closes the `{` at `open`; an escape is skipped whole.
fn matching_close(b: &[u8], open: usize, end: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut k = open;
    while k < end {
        match b[k] {
            b'\\' => {
                k = escape_end(b, k, end);
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// The first `:` in `from..to` outside any bracket; an escape is skipped
/// whole.
fn format_colon(b: &[u8], from: usize, to: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut k = from;
    while k < to {
        match b[k] {
            b'\\' => {
                k = escape_end(b, k, to);
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some(k),
            _ => {}
        }
        k += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(body: &str) -> Vec<Piece> {
        let src = format!("\"{body}\"");
        pieces(&src, 1, src.len() - 1)
    }

    #[test]
    fn escapes_are_read_before_holes() {
        assert_eq!(of(r"a\u{7B}b\\"), [Piece::Text(1, 11)]);
        assert_eq!(
            of(r"\\{x}"),
            [
                Piece::Text(1, 3),
                Piece::Hole {
                    open: 3,
                    colon: None,
                    close: 5
                }
            ]
        );
    }

    #[test]
    fn a_hole_runs_to_its_matching_brace() {
        assert_eq!(
            of("{if a {1} else {2}:3}"),
            [Piece::Hole {
                open: 1,
                colon: Some(19),
                close: 21
            }]
        );
    }

    #[test]
    fn unclosed_and_stray_braces_are_pieces() {
        assert_eq!(
            of("a}{b"),
            [
                Piece::Text(1, 2),
                Piece::Stray(2),
                Piece::Unclosed { open: 3, end: 5 }
            ]
        );
    }
}
