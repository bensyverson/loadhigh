//! Delta debugging (Zeller and Hildebrandt's ddmin, complements only): a
//! failing program shrunk by lines, then by tokens, while a predicate
//! still holds.

use ldh_syntax::TokenKind;

/// The smallest program found that still satisfies `fails`, removing
/// chunks of lines and then of tokens, with at most `budget` calls of
/// `fails`. `source` itself is returned when `fails` does not hold on it.
pub fn minimize(source: &str, budget: usize, mut fails: impl FnMut(&str) -> bool) -> String {
    let mut calls = 0;
    let mut test = |s: &str| {
        if calls >= budget {
            return false;
        }
        calls += 1;
        fails(s)
    };
    if !test(source) {
        return source.to_owned();
    }
    let lines = ddmin(line_units(source), concat, &mut test);
    let joined = concat(&lines);
    spaced(&ddmin(token_units(&joined), spaced, &mut test))
}

/// `units` with as many removed as `test` allows: chunks of halving size,
/// each chunk's complement kept when it still fails.
fn ddmin(
    mut units: Vec<String>,
    join: fn(&[String]) -> String,
    test: &mut impl FnMut(&str) -> bool,
) -> Vec<String> {
    let mut n = 2;
    while units.len() >= 2 {
        let chunk = units.len().div_ceil(n);
        let mut reduced = false;
        let mut start = 0;
        while start < units.len() {
            let end = (start + chunk).min(units.len());
            let rest = join(&[&units[..start], &units[end..]].concat());
            if test(&rest) {
                units.drain(start..end);
                n = (n - 1).max(2);
                reduced = true;
                break;
            }
            start = end;
        }
        if !reduced {
            if n >= units.len() {
                break;
            }
            n = (n * 2).min(units.len());
        }
    }
    if units.len() == 1 && test("") {
        units.clear();
    }
    units
}

fn concat(units: &[String]) -> String {
    units.concat()
}

/// `units` joined, with a space where two words would otherwise run into
/// one (`max` and `200`, with what stood between removed, become
/// `max 200`, not `max200`).
fn spaced(units: &[String]) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    for u in units {
        if out.ends_with(word) && u.starts_with(word) {
            out.push(' ');
        }
        out.push_str(u);
    }
    out
}

/// The source's lines, each with its newline.
fn line_units(source: &str) -> Vec<String> {
    source.split_inclusive('\n').map(str::to_owned).collect()
}

/// The source's tokens, each with the spaces and comment after it on its
/// line; a newline starts a unit of its own, with the next line's indent.
fn token_units(source: &str) -> Vec<String> {
    let (tokens, _) = ldh_syntax::lex(source);
    let mut units: Vec<String> = Vec::new();
    for t in &tokens {
        let text = &source[t.start..t.start + t.len];
        let glue = matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment);
        match units.last_mut() {
            Some(last) if glue => last.push_str(text),
            _ => units.push(text.to_owned()),
        }
    }
    // Text the lexer covers no token of would be lost: keep the lines.
    if units.concat() != source {
        return line_units(source);
    }
    units
}
