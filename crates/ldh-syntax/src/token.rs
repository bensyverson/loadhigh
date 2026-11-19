//! The tokens: one per terminal of the grammar (named after the retired Lark
//! grammar's terminals), plus the trivia (whitespace, newlines, comments),
//! which the CST keeps.

/// What a token is. Every word, keyword or not, lexes as [`TokenKind::Ident`]:
/// whether `at` or `start` is a keyword depends on where it stands, which
/// only the parser knows (02 ▸ Lexical rules: contextual keywords).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Ident,
    Int,
    Hex,
    Bin,
    Fixed,
    /// `16x16`, one token.
    Size,
    /// `32k`, a byte count in kibibytes, one token; only a manifest
    /// setting's value takes it (rulings ▸ Eighty-fifth round 1).
    Kilobytes,
    String,
    /// A quote of a string literal with holes, which the parser splits
    /// into quotes, text and holes (template.rs); never lexed.
    Quote,
    /// A run of such a literal's text, as written (escapes unread).
    StringText,
    /// A hole's format, after its `:`: `3`, `03`, `+`, `fx`.
    HoleFormat,
    RawString,
    Char,
    Color,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    DotDot,
    DotDotEq,
    /// `...`, which no rule takes: D-RANGE-SPELLING, read as `..=`
    /// (rulings ▸ Twenty-eighth round 5).
    DotDotDot,
    Semi,
    Arrow,
    FatArrow,
    Question,
    /// `?.`, optional chaining; lexed only before a word, so `Ball?` stays
    /// a type's mark (rulings ▸ Fifty-first round 12).
    QuestionDot,
    /// `??`, the default operator.
    QuestionQuestion,
    Eq,
    EqEq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Bang,
    AmpAmp,
    PipePipe,
    Shl,
    Shr,
    SatAdd,
    SatSub,
    WrapAdd,
    WrapSub,
    WrapMul,
    AsBang,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    ShrEq,
    SatAddEq,
    SatSubEq,
    WrapAddEq,
    WrapSubEq,
    WrapMulEq,
    Whitespace,
    /// One line break, `\n` or `\r\n`.
    Newline,
    Comment,
    /// A character no terminal starts with.
    Error,
}

impl TokenKind {
    /// Trivia: kept in the CST, skipped by the grammar. A `;` is not trivia:
    /// it is a terminator, but the parser reads it through the newline rule.
    pub const fn is_trivia(self) -> bool {
        matches!(
            self,
            TokenKind::Whitespace | TokenKind::Newline | TokenKind::Comment
        )
    }

    /// `=` or a compound assignment operator (`+=`, `+|=`, `<<=`, …).
    pub const fn is_assign_op(self) -> bool {
        use TokenKind::*;
        matches!(
            self,
            Eq | PlusEq
                | MinusEq
                | StarEq
                | SlashEq
                | PercentEq
                | AmpEq
                | PipeEq
                | CaretEq
                | ShlEq
                | ShrEq
                | SatAddEq
                | SatSubEq
                | WrapAddEq
                | WrapSubEq
                | WrapMulEq
        )
    }

    /// A newline after a token of this kind continues the statement
    /// (02 ▸ Lexical rules): binary and assignment operators, commas,
    /// opening brackets, `=>` and `->`. The words `else`, `with` and
    /// `finally` continue too; [`crate::keyword::continues_after_word`] has them.
    pub const fn continues_line(self) -> bool {
        use TokenKind::*;
        matches!(
            self,
            Plus | Minus
                | Star
                | Slash
                | Percent
                | Amp
                | Pipe
                | Caret
                | Shl
                | Shr
                | AmpAmp
                | PipePipe
                | EqEq
                | Neq
                | Lt
                | Le
                | Gt
                | Ge
                | DotDot
                | DotDotEq
                | DotDotDot
                | SatAdd
                | SatSub
                | WrapAdd
                | WrapSub
                | WrapMul
                | QuestionQuestion
                | Comma
                | LParen
                | LBrack
                | LBrace
                | Eq
                | PlusEq
                | MinusEq
                | StarEq
                | SlashEq
                | PercentEq
                | AmpEq
                | PipeEq
                | CaretEq
                | ShlEq
                | ShrEq
                | SatAddEq
                | SatSubEq
                | WrapAddEq
                | WrapSubEq
                | WrapMulEq
                | FatArrow
                | Arrow
        )
    }
}

/// One token: its kind and the bytes of the source it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// The byte offset of its first byte.
    pub start: usize,
    /// Its length in bytes, never zero.
    pub len: usize,
}

impl Token {
    pub const fn end(&self) -> usize {
        self.start + self.len
    }

    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end()]
    }
}

/// Why a stretch of source did not lex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexErrorKind {
    /// A backslash in a string that is not `\" \\ \n \u{…} \g{…}`.
    BadEscape,
    /// A string with no closing quote before the end of its line.
    UnterminatedString,
    /// A `"""` with no closing `"""`.
    UnterminatedRawString,
    /// A character literal that is not `'c'` or `'\c'`.
    BadChar,
    /// A character no terminal starts with.
    UnknownCharacter,
}

/// A lexing problem at a byte range; the token there still exists, so the
/// parser goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub start: usize,
    pub end: usize,
}
