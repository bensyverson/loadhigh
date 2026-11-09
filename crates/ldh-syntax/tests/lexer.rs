//! The lexer: tokens cover every byte, and each terminal of scripts/ldh.lark
//! lexes as one token.

use ldh_syntax::{LexErrorKind, TokenKind as K, lex};

fn kinds(src: &str) -> Vec<K> {
    lex(src)
        .0
        .into_iter()
        .map(|t| t.kind)
        .filter(|k| *k != K::Whitespace)
        .collect()
}

#[test]
fn numbers_sizes_and_fixed_point_are_one_token_each() {
    assert_eq!(
        kinds("12 0xFF 0b1010 1.5 .25 16x16 0x_1"),
        [K::Int, K::Hex, K::Bin, K::Fixed, K::Fixed, K::Size, K::Hex]
    );
}

#[test]
fn a_range_is_not_fixed_point() {
    assert_eq!(kinds("0..5"), [K::Int, K::DotDot, K::Int]);
    assert_eq!(kinds("0..=5"), [K::Int, K::DotDotEq, K::Int]);
    assert_eq!(kinds("a.b"), [K::Ident, K::Dot, K::Ident]);
}

#[test]
fn operators_take_the_longest_match() {
    assert_eq!(
        kinds("+|= -|= +| -| <<= >>= << >> <= >= == != => -> && || as! as"),
        [
            K::SatAddEq,
            K::SatSubEq,
            K::SatAdd,
            K::SatSub,
            K::ShlEq,
            K::ShrEq,
            K::Shl,
            K::Shr,
            K::Le,
            K::Ge,
            K::EqEq,
            K::Neq,
            K::FatArrow,
            K::Arrow,
            K::AmpAmp,
            K::PipePipe,
            K::AsBang,
            K::Ident,
        ]
    );
}

#[test]
fn trivia_is_kept() {
    assert_eq!(
        kinds("a // note\r\n;b"),
        [K::Ident, K::Comment, K::Newline, K::Semi, K::Ident]
    );
}

#[test]
fn strings_take_the_four_escapes() {
    let src = r#""a\"b\\c\n\u{2665}\g{btn_a}""#;
    let (tokens, errors) = lex(src);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, K::String);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn an_unknown_or_malformed_escape_is_a_lex_error() {
    for src in [
        r#""\t""#,
        r#""\u{}""#,
        r#""\u{1234567}""#,
        r#""\u{zz}""#,
        r#""\g{}""#,
        r#""\g{1a}""#,
        r#""\u2665""#,
    ] {
        let (tokens, errors) = lex(src);
        assert_eq!(tokens.len(), 1, "{src}: one string token, for recovery");
        assert_eq!(errors.len(), 1, "{src}");
        assert_eq!(errors[0].kind, LexErrorKind::BadEscape, "{src}");
    }
}

#[test]
fn a_string_ends_at_the_line() {
    let (tokens, errors) = lex("\"abc\nx");
    assert_eq!(errors[0].kind, LexErrorKind::UnterminatedString);
    assert_eq!(tokens[0].kind, K::String);
    assert_eq!(tokens[1].kind, K::Newline);
}

#[test]
fn raw_strings_chars_and_colors() {
    assert_eq!(
        kinds("\"\"\"a\n\"b\"\n\"\"\" '#' '\\'' #fff"),
        [K::RawString, K::Char, K::Char, K::Color]
    );
}

/// COLOR is `#` and 3 to 6 hex digits; with fewer, `#` starts no token.
#[test]
fn a_color_has_at_least_three_digits() {
    assert_eq!(kinds("#1"), [K::Error, K::Int]);
    assert_eq!(kinds("#12"), [K::Error, K::Int]);
    assert_eq!(kinds("#ab"), [K::Error, K::Ident]);
    assert_eq!(kinds("#123 #abcdef"), [K::Color, K::Color]);
    let (_, errors) = lex("#12");
    assert_eq!(errors[0].kind, LexErrorKind::UnknownCharacter);
    assert_eq!((errors[0].start, errors[0].end), (0, 1));
}

/// COMMENT is `//[^\n]*`: a lone `\r` does not end it, but the `\r` of a
/// `\r\n` belongs to the newline.
#[test]
fn a_comment_runs_to_the_newline() {
    let (tokens, errors) = lex("// a\rb\nx");
    assert!(errors.is_empty());
    let kinds: Vec<K> = tokens.iter().map(|t| t.kind).collect();
    assert_eq!(kinds, [K::Comment, K::Newline, K::Ident]);
    assert_eq!(tokens[0].len, 6);
    let (tokens, _) = lex("// a\r\nx");
    assert_eq!((tokens[0].kind, tokens[0].len), (K::Comment, 4));
    assert_eq!((tokens[1].kind, tokens[1].len), (K::Newline, 2));
    let (tokens, _) = lex("// a\r");
    assert_eq!((tokens.len(), tokens[0].len), (1, 5));
}

#[test]
fn an_unknown_character_is_an_error_token() {
    let (tokens, errors) = lex("a @ b");
    assert_eq!(tokens[2].kind, K::Error);
    assert_eq!(errors[0].kind, LexErrorKind::UnknownCharacter);
}

/// A tiny deterministic generator, so the property tests need no crate.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

const PIECES: &[&str] = &[
    "a", "_x9", "let", "12", "0x", "1.", ".", "..", "\"", "\\", "\"\"\"", "'", "#", "x", "\n",
    "\r\n", " ", "\t", "//", "+", "|", "=", "-", "<", ">", "!", "&", "{", "}", "(", ")", "é", "が",
    "@", ";", ",", ":", "u{", "g{", "}",
];

#[test]
fn tokens_cover_every_byte_of_any_input() {
    let mut rng = Lcg(7);
    for _ in 0..2000 {
        let n = (rng.next() % 24) as usize;
        let src: String = (0..n)
            .map(|_| PIECES[(rng.next() as usize) % PIECES.len()])
            .collect();
        let (tokens, _) = lex(&src);
        let mut at = 0;
        for t in &tokens {
            assert_eq!(t.start, at, "{src:?}: a gap or overlap");
            assert!(t.len > 0, "{src:?}: an empty token");
            at += t.len;
        }
        assert_eq!(at, src.len(), "{src:?}");
        assert!(src.is_char_boundary(at));
    }
}
