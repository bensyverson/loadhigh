//! The lexer, parser, lossless CST and AST.
//!
//! [`parse`] turns one file's text into a [`Parse`]: a concrete syntax tree
//! that holds every byte of the source (comments and whitespace included,
//! so [`Parse::reprint`] gives the source back exactly), and the syntax
//! errors, several per file, since the parser recovers at each statement.
//! [`check`] adds the structural checks that 02 puts after the parse
//! (D-SCENE-SETTING-IN-ACTOR and its kin). [`ast`] gives typed views over the
//! tree. This parser is the language's normative grammar, with design part
//! 02's lexical rules (it replaced the Lark grammar `scripts/ldh.lark`,
//! retired on 2026-11-12, rulings ▸ Fifty-seventh round 1). A string literal
//! that stands as an expression has its template holes parsed into the
//! tree, each a `Hole` node holding an expression ([`ast::Hole`]).
//!
//! Every syntax error is an [`ldh_diag::Diagnostic`]: a mistake design part
//! 08 names gets its code, and any other is D-SYNTAX (rulings ▸ Twenty-third
//! round 4). Input that nests past the parser's limits (256 levels of
//! brackets, blocks and the like, or a tree 1,024 nodes deep, as a long chain
//! `1 + 1 + …` builds; 02 ▸ Notes ▸ Nesting limits) is D-NESTING-TOO-DEEP,
//! so a pass that recurses over a tree never meets one deeper than 1,024
//! nodes.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

use ldh_diag::Diagnostic;

pub mod ast;
mod cst;
mod error;
mod keyword;
mod lexer;
mod member_order;
mod parser;
mod syntax_kind;
mod template;
mod token;
mod validate;

pub use cst::{SyntaxElement, SyntaxNode};
pub use keyword::{BUTTONS, RESERVED, is_reserved};
pub use lexer::lex;
pub use member_order::member_order;
pub use syntax_kind::NodeKind;
pub use token::{LexError, LexErrorKind, Token, TokenKind};

/// One parsed file: its source, its tree and its syntax errors.
#[derive(Debug, Clone)]
pub struct Parse {
    file: String,
    source: String,
    line_starts: Vec<usize>,
    root: SyntaxNode,
    errors: Vec<Diagnostic>,
}

impl Parse {
    /// The file name the parse was given, as the diagnostics' spans name it.
    pub fn file_name(&self) -> &str {
        &self.file
    }

    /// A diagnostic span over bytes `start..end` of the source.
    pub fn span(&self, start: usize, end: usize) -> ldh_diag::Span {
        let line = self.line_starts.partition_point(|&s| s <= start) - 1;
        ldh_diag::Span {
            file: self.file.clone(),
            start,
            end,
            line: (line + 1) as u32,
            col: error::column(&self.source, self.line_starts[line], start),
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// The tree's root, a [`NodeKind::SourceFile`].
    pub fn root(&self) -> &SyntaxNode {
        &self.root
    }

    /// The syntax errors, in source order.
    pub fn errors(&self) -> &[Diagnostic] {
        &self.errors
    }

    /// The text the tree holds, token by token: the source, byte for byte.
    pub fn reprint(&self) -> String {
        self.root
            .tokens()
            .iter()
            .map(|t| t.text(&self.source))
            .collect()
    }

    /// The typed view of the tree.
    pub fn file(&self) -> ast::SourceFile<'_> {
        ast::SourceFile::new(&self.root, &self.source)
    }
}

/// Parses `source`, the text of the file `file` names (used in the spans of
/// the diagnostics).
pub fn parse(file: &str, source: &str) -> Parse {
    let (tokens, lex_errors) = lex(source);
    let (root, errors) = parser::parse_tokens(file, source, tokens, &lex_errors);
    let mut line_starts = vec![0];
    line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
    Parse {
        file: file.to_owned(),
        source: source.to_owned(),
        line_starts,
        root,
        errors,
    }
}

/// [`parse`], then the structural checks that follow the parse (02 ▸ Notes:
/// "checked, not parsed"), whose diagnostics join the syntax errors.
pub fn check(file: &str, source: &str) -> Parse {
    let mut result = parse(file, source);
    let mut more = validate::validate(file, &result);
    result.errors.append(&mut more);
    result.errors.sort_by_key(|e| e.primary.start);
    result
}
