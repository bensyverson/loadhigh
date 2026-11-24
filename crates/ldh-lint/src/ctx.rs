//! What every lint reads: the program's own files and its accepted typed
//! AST, and the spans, source text and lines its origins name.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Link, Origin, Program};
use ldh_syntax::Parse;

/// The program a lint judges.
pub struct Ctx<'a> {
    /// The program's own files, numbered as the typed AST's file ids; a
    /// std module's file comes after them and is never judged.
    pub parses: &'a [Parse],
    pub typed: &'a Program,
}

impl<'a> Ctx<'a> {
    pub fn new(parses: &'a [Parse], typed: &'a Program) -> Self {
        Ctx { parses, typed }
    }

    /// Whether `origin` is source the author wrote in one of the program's
    /// own files: not a std module's, not a node the elaborator made.
    pub fn own(&self, origin: Origin) -> bool {
        (origin.file.0 as usize) < self.parses.len() && matches!(origin.link, Link::Cst(_))
    }

    /// Whether `origin` lies in one of the program's own files, made by
    /// the elaborator or not.
    pub fn in_program(&self, origin: Origin) -> bool {
        (origin.file.0 as usize) < self.parses.len()
    }

    pub fn parse(&self, origin: Origin) -> &'a Parse {
        &self.parses[origin.file.0 as usize]
    }

    pub fn span(&self, origin: Origin) -> ldh_diag::Span {
        self.parse(origin)
            .span(origin.span.start as usize, origin.span.end as usize)
    }

    /// The source text `origin` covers, untrimmed.
    pub fn text(&self, origin: Origin) -> &'a str {
        let src = self.parse(origin).source();
        src.get(origin.span.start as usize..origin.span.end as usize)
            .unwrap_or("")
    }

    /// The line `origin` starts on, from 1.
    pub fn line(&self, origin: Origin) -> u32 {
        self.span(origin).line
    }

    /// `code` at `origin` with 08's wording, `args` filling its holes.
    pub fn diag(&self, code: Code, origin: Origin, args: &[(&str, &str)]) -> Diagnostic {
        Diagnostic::from_catalog(code, self.span(origin), args)
            .expect("08's template, filled with its holes")
    }

    /// As [`Ctx::diag`] with 08's further wording `n` (0 is the second).
    pub fn diag_alternative(
        &self,
        code: Code,
        n: usize,
        origin: Origin,
        args: &[(&str, &str)],
    ) -> Diagnostic {
        Diagnostic::from_catalog_alternative(code, n, self.span(origin), args)
            .expect("08's template, filled with its holes")
    }
}
