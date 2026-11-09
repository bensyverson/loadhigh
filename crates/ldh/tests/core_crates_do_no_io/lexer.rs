//! A minimal Rust lexer: enough to blank comments and strings and split
//! what is left into tokens.

/// `source` with every comment and string or char literal replaced by
/// spaces, newlines kept so line numbers still hold.
pub(crate) fn blank_comments_and_strings(source: &str) -> Vec<char> {
    let src: Vec<char> = source.chars().collect();
    let mut out = src.clone();
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let blank = |out: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut out[from..to.min(src.len())] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < src.len() {
        let at = |k: usize| src.get(k).copied();
        let start = i;
        if at(i) == Some('/') && at(i + 1) == Some('/') {
            while i < src.len() && src[i] != '\n' {
                i += 1;
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('/') && at(i + 1) == Some('*') {
            let mut depth = 0;
            while i < src.len() {
                if at(i) == Some('/') && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if at(i) == Some('*') && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('r')
            && (i == 0
                || !is_ident(src[i - 1])
                || (src[i - 1] == 'b' && (i < 2 || !is_ident(src[i - 2]))))
            && matches!(at(i + 1), Some('#' | '"'))
        {
            let mut hashes = 0;
            let mut j = i + 1;
            while at(j) == Some('#') {
                hashes += 1;
                j += 1;
            }
            if at(j) != Some('"') {
                i += 1;
                continue;
            }
            j += 1;
            loop {
                match at(j) {
                    None => break,
                    Some('"') if (1..=hashes).all(|h| at(j + h) == Some('#')) => {
                        j += 1 + hashes;
                        break;
                    }
                    _ => j += 1,
                }
            }
            i = j;
            blank(&mut out, start, i);
        } else if at(i) == Some('"') {
            i += 1;
            while let Some(c) = at(i) {
                i += if c == '\\' { 2 } else { 1 };
                if c == '"' {
                    break;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('\'') && at(i + 1) == Some('\\') {
            i += 2;
            while let Some(c) = at(i) {
                i += 1;
                if c == '\'' {
                    break;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('\'') && at(i + 2) == Some('\'') {
            i += 3;
            blank(&mut out, start, i);
        } else {
            i += 1;
        }
    }
    out
}

/// The identifiers, `::` and single punctuation of `chars`, each with its
/// 1-based line.
pub(crate) fn tokens(chars: &[char]) -> Vec<(usize, String)> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push((line, chars[start..i].iter().collect()));
        } else if c == ':' && chars.get(i + 1) == Some(&':') {
            tokens.push((line, "::".to_string()));
            i += 2;
        } else {
            tokens.push((line, c.to_string()));
            i += 1;
        }
    }
    tokens
}
