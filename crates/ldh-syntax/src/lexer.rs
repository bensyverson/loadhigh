//! The lexer: source text to tokens, trivia included, so that the tokens'
//! texts concatenate to the source.
//!
//! It is not contextual: every word is an `Ident`, and the parser decides
//! which words are keywords where. Two terminals that
//! only the context separates are lexed one way and read by the parser:
//! `0x16` is `Hex` here, and the parser accepts it where a `SIZE` goes.

use crate::token::{LexError, LexErrorKind, Token, TokenKind};

/// The UTF-8 byte-order mark, U+FEFF.
pub(crate) const BOM: &str = "\u{feff}";

/// Lexes `source` into tokens covering every byte, and the lexing problems.
/// A string that does not lex still becomes a `String` token (to the end of
/// its line at most), so the parser can go on past it.
pub fn lex(source: &str) -> (Vec<Token>, Vec<LexError>) {
    let mut lexer = Lexer {
        src: source.as_bytes(),
        text: source,
        pos: 0,
        tokens: Vec::new(),
        errors: Vec::new(),
    };
    // One leading byte-order mark is whitespace (rulings ▸ Twenty-eighth
    // round 3); any other is a character no token starts with.
    if source.starts_with(BOM) {
        lexer.pos = BOM.len();
        lexer.tokens.push(Token {
            kind: TokenKind::Whitespace,
            start: 0,
            len: BOM.len(),
        });
    }
    while lexer.pos < lexer.src.len() {
        let start = lexer.pos;
        let kind = lexer.next_kind();
        debug_assert!(lexer.pos > start);
        lexer.tokens.push(Token {
            kind,
            start,
            len: lexer.pos - start,
        });
    }
    (lexer.tokens, lexer.errors)
}

struct Lexer<'a> {
    src: &'a [u8],
    text: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    errors: Vec<LexError>,
}

fn is_word_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Three-, two- and one-byte operators, longest first.
const OPERATORS: &[(&str, TokenKind)] = {
    use TokenKind::*;
    &[
        ("+|=", SatAddEq),
        ("-|=", SatSubEq),
        ("+%=", WrapAddEq),
        ("-%=", WrapSubEq),
        ("*%=", WrapMulEq),
        ("<<=", ShlEq),
        (">>=", ShrEq),
        ("...", DotDotDot),
        ("..=", DotDotEq),
        ("+|", SatAdd),
        ("-|", SatSub),
        ("+%", WrapAdd),
        ("-%", WrapSub),
        ("*%", WrapMul),
        ("<<", Shl),
        (">>", Shr),
        ("<=", Le),
        (">=", Ge),
        ("==", EqEq),
        ("!=", Neq),
        ("=>", FatArrow),
        ("->", Arrow),
        ("&&", AmpAmp),
        ("||", PipePipe),
        ("??", QuestionQuestion),
        ("..", DotDot),
        ("+=", PlusEq),
        ("-=", MinusEq),
        ("*=", StarEq),
        ("/=", SlashEq),
        ("%=", PercentEq),
        ("&=", AmpEq),
        ("|=", PipeEq),
        ("^=", CaretEq),
        ("(", LParen),
        (")", RParen),
        ("[", LBrack),
        ("]", RBrack),
        ("{", LBrace),
        ("}", RBrace),
        (",", Comma),
        (":", Colon),
        (".", Dot),
        (";", Semi),
        ("?", Question),
        ("=", Eq),
        ("<", Lt),
        (">", Gt),
        ("+", Plus),
        ("-", Minus),
        ("*", Star),
        ("/", Slash),
        ("%", Percent),
        ("&", Amp),
        ("|", Pipe),
        ("^", Caret),
        ("~", Tilde),
        ("!", Bang),
    ]
};

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn rest(&self) -> &[u8] {
        &self.src[self.pos..]
    }

    fn eat_while(&mut self, f: impl Fn(u8) -> bool) -> usize {
        let start = self.pos;
        while self.pos < self.src.len() && f(self.src[self.pos]) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn error(&mut self, kind: LexErrorKind, start: usize) {
        self.errors.push(LexError {
            kind,
            start,
            end: self.pos,
        });
    }

    fn next_kind(&mut self) -> TokenKind {
        let b = self.peek(0);
        match b {
            b' ' | b'\t' => {
                self.eat_while(|b| b == b' ' || b == b'\t');
                TokenKind::Whitespace
            }
            b'\n' => {
                self.pos += 1;
                TokenKind::Newline
            }
            b'\r' if self.peek(1) == b'\n' => {
                self.pos += 2;
                TokenKind::Newline
            }
            b'/' if self.peek(1) == b'/' => {
                // COMMENT is `//[^\n]*`, but the `\r` of a `\r\n` is the
                // newline's, so that a CRLF file's newlines lex alike.
                while self.pos < self.src.len()
                    && self.peek(0) != b'\n'
                    && !self.rest().starts_with(b"\r\n")
                {
                    self.pos += 1;
                }
                TokenKind::Comment
            }
            b'"' if self.rest().starts_with(b"\"\"\"") => self.raw_string(),
            b'"' => self.string(),
            b'\'' => self.char_literal(),
            // COLOR is 3 to 6 hex digits; a longer run lexes as a color and
            // the extra digits as a word, and a
            // shorter one leaves `#` starting no token.
            b'#' if (1..=3).all(|i| self.peek(i).is_ascii_hexdigit()) => {
                self.pos += 1;
                let n = self.eat_while(|b| b.is_ascii_hexdigit());
                if n > 6 {
                    self.pos -= n - 6;
                }
                TokenKind::Color
            }
            b'0'..=b'9' => self.number(),
            // QDOT, `/\?\.(?=[A-Za-z_])/`: only before a word (02 ▸ Operators).
            b'?' if self.peek(1) == b'.' && is_word_start(self.peek(2)) => {
                self.pos += 2;
                TokenKind::QuestionDot
            }
            b'.' if self.peek(1).is_ascii_digit() => {
                self.pos += 1;
                self.eat_while(|b| b.is_ascii_digit());
                TokenKind::Fixed
            }
            _ if is_word_start(b) => {
                let start = self.pos;
                self.eat_while(is_word);
                if &self.src[start..self.pos] == b"as" && self.peek(0) == b'!' {
                    self.pos += 1;
                    return TokenKind::AsBang;
                }
                TokenKind::Ident
            }
            _ => {
                for (text, kind) in OPERATORS {
                    if self.rest().starts_with(text.as_bytes()) {
                        self.pos += text.len();
                        return *kind;
                    }
                }
                let start = self.pos;
                let width = self.text[start..].chars().next().map_or(1, char::len_utf8);
                self.pos += width;
                self.error(LexErrorKind::UnknownCharacter, start);
                TokenKind::Error
            }
        }
    }

    fn number(&mut self) -> TokenKind {
        let radix = |b: u8| match b {
            b'x' => Some((TokenKind::Hex, u8::is_ascii_hexdigit as fn(&u8) -> bool)),
            b'b' => Some((
                TokenKind::Bin,
                (|b: &u8| *b == b'0' || *b == b'1') as fn(&u8) -> bool,
            )),
            _ => None,
        };
        if self.peek(0) == b'0'
            && let Some((kind, digit)) = radix(self.peek(1))
        {
            let after = self.peek(2);
            if digit(&after) || after == b'_' {
                self.pos += 2;
                self.eat_while(|b| digit(&b) || b == b'_');
                return kind;
            }
        }
        self.eat_while(|b| b.is_ascii_digit());
        if self.peek(0) == b'x' && self.peek(1).is_ascii_digit() {
            self.pos += 1;
            self.eat_while(|b| b.is_ascii_digit());
            return TokenKind::Size;
        }
        if self.peek(0) == b'.' && self.peek(1).is_ascii_digit() {
            self.pos += 1;
            self.eat_while(|b| b.is_ascii_digit());
            return TokenKind::Fixed;
        }
        // `32k`, unless the `k` starts a longer word (`32kb`).
        let next = self.peek(1);
        if self.peek(0) == b'k' && !(next.is_ascii_alphanumeric() || next == b'_') {
            self.pos += 1;
            return TokenKind::Kilobytes;
        }
        TokenKind::Int
    }

    fn raw_string(&mut self) -> TokenKind {
        let start = self.pos;
        self.pos += 3;
        match self.text[self.pos..].find("\"\"\"") {
            Some(i) => self.pos += i + 3,
            None => {
                self.pos = self.src.len();
                self.error(LexErrorKind::UnterminatedRawString, start);
            }
        }
        TokenKind::RawString
    }

    /// `"…"` with the escapes `\" \\ \n \{ \} \u{1–6 hex} \g{identifier}`.
    fn string(&mut self) -> TokenKind {
        let start = self.pos;
        self.pos += 1;
        let mut bad_escape = None;
        loop {
            let ends_line = self.pos >= self.src.len()
                || self.peek(0) == b'\n'
                || self.rest().starts_with(b"\r\n");
            if ends_line {
                self.error(LexErrorKind::UnterminatedString, start);
                return TokenKind::String;
            }
            match self.peek(0) {
                b'"' => {
                    self.pos += 1;
                    break;
                }
                b'\\' => {
                    let escape_start = self.pos;
                    if !self.escape() && bad_escape.is_none() {
                        bad_escape = Some(escape_start);
                    }
                }
                _ => self.pos += 1,
            }
        }
        if bad_escape.is_some() {
            self.error(LexErrorKind::BadEscape, start);
        }
        TokenKind::String
    }

    /// Reads one escape at a backslash; false if it is not one of them.
    /// Always moves past the backslash (and a following character on the
    /// same line), so a bad escape is skipped, not re-read.
    fn escape(&mut self) -> bool {
        self.pos += 1;
        let c = self.peek(0);
        match c {
            b'"' | b'\\' | b'n' | b'{' | b'}' => {
                self.pos += 1;
                true
            }
            b'u' | b'g' if self.peek(1) == b'{' => {
                let body_start = self.pos + 2;
                let close = self.src[body_start..]
                    .iter()
                    .position(|b| !is_word(*b))
                    .map(|i| body_start + i);
                let Some(close) = close.filter(|&i| self.src[i] == b'}') else {
                    self.pos += 1;
                    return false;
                };
                let body = &self.src[body_start..close];
                let ok = if c == b'u' {
                    (1..=6).contains(&body.len()) && body.iter().all(u8::is_ascii_hexdigit)
                } else {
                    body.first().is_some_and(|b| is_word_start(*b))
                };
                self.pos = close + 1;
                ok
            }
            b'\n' | b'\r' | 0 => false,
            _ => {
                let width = self.text[self.pos..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                self.pos += width;
                false
            }
        }
    }

    /// `'c'` or `'\c'`, as CHAR: `'(\\.|[^'\\])'`.
    fn char_literal(&mut self) -> TokenKind {
        let start = self.pos;
        let rest = &self.text[start + 1..];
        let mut chars = rest.chars();
        let body = match chars.next() {
            Some('\\') => chars
                .next()
                .filter(|c| *c != '\n')
                .map(|c| 1 + c.len_utf8()),
            Some(c) if c != '\'' => Some(c.len_utf8()),
            _ => None,
        };
        if let Some(n) = body
            && rest[n..].starts_with('\'')
        {
            self.pos = start + 1 + n + 1;
            return TokenKind::Char;
        }
        self.pos += 1;
        self.error(LexErrorKind::BadChar, start);
        TokenKind::Error
    }
}
