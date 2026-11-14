//! Declarations question 432 gave a diagnostic in place of D-CHECKER-GAP
//! (rulings ▸ Eighty-second round 3): an array length no type holds,
//! D-LITERAL-RANGE; a table's row type that is no record, a table row of
//! another count than its columns and a pool's kind that is no actor kind,
//! D-TYPE-MISMATCH. The walk judges none of them.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Origin, Span};

use super::super::stmt::Row;
use super::super::tree::Ident;
use super::{Elab, Reported};
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Elab<'a, '_> {
    /// D-LITERAL-RANGE at an array length in written type `t` (of the file
    /// `at` is in) past the largest length a type holds, a `u32`:
    /// `5000000000 does not fit an array length (max 4294967295) in
    /// u8[5000000000]`. None where every length fits.
    #[inline(never)]
    pub(super) fn overlong_length(
        &mut self,
        t: ldh_syntax::ast::TypeRef<'a>,
        at: Origin,
    ) -> Option<Reported> {
        let node = t.syntax();
        let text = node.text().trim_end();
        let (start, _) = node.range();
        let mut from = 0;
        while let Some(open) = text[from..].find('[').map(|i| from + i) {
            let close = text[open..].find(']').map_or(text.len(), |i| open + i);
            let digits = text[open + 1..close].trim();
            from = close.min(text.len());
            // A length past a u64 is past a u32 too (review rv84a F5).
            if digits.is_empty()
                || !digits.bytes().all(|b| b.is_ascii_digit())
                || digits
                    .parse::<u64>()
                    .is_ok_and(|n| n <= u64::from(u32::MAX))
            {
                continue;
            }
            let lead = text[open + 1..close].len() - text[open + 1..close].trim_start().len();
            let s = start + open + 1 + lead;
            let at = self.word_origin(at, s, s + digits.len());
            let message = format!(
                "{digits} does not fit an array length (max {}) in {text}",
                u32::MAX
            );
            let d = Diagnostic::new(Code::LiteralRange, self.span(at.file.0, at.span), message)
                .with_remedy("write a length the cartridge's memory can hold".to_owned());
            self.report_moved(vec![d]);
            return Some(Reported::issued());
        }
        None
    }

    /// D-TYPE-MISMATCH at row `r` of table `table`, whose cells are not
    /// one per column: `expected 1 cell in row A of table foes, found 2
    /// cells (A: 1 2)`, as a destructuring's count is worded.
    #[inline(never)]
    pub(super) fn row_count(
        &mut self,
        r: &Row<'a>,
        table: &str,
        columns: &[Ident<'a>],
    ) -> Reported {
        let plural = |n: usize, one: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {one}s")
            }
        };
        let row = r.name.map_or("", |n| n.text);
        let text = self.text(r.origin).trim().to_owned();
        let message = format!(
            "expected {} in row {row} of table {table}, found {} ({text})",
            plural(columns.len(), "cell"),
            plural(r.cells.len(), "cell"),
        );
        let names: Vec<&str> = columns.iter().map(|c| c.text).collect();
        let remedy = format!("write one cell per column: {}", names.join(" "));
        let d = Diagnostic::new(
            Code::TypeMismatch,
            self.span(r.origin.file.0, r.origin.span),
            message,
        )
        .with_remedy(remedy);
        self.report(d)
    }

    /// [`Self::wrong_sort`] for table `name` at `origin`, whose row type
    /// is no record; None where the row type cannot be read or named.
    #[inline(never)]
    pub(super) fn table_of_no_record(
        &mut self,
        origin: Origin,
        name: &str,
        columns: &[Ident<'a>],
    ) -> Option<Reported> {
        // The row type is the word after the item's first `:`.
        let text = self.text(origin);
        let colon = text.find(':')?;
        let rest = &text[colon + 1..];
        let lead = rest.len() - rest.trim_start().len();
        let len = rest[lead..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len() - lead);
        let word = rest[lead..lead + len].to_owned();
        let start = origin.span.start as usize + colon + 1 + lead;
        // A row type two modules bring in is D-AMBIGUOUS-NAME, as any
        // written type is (review rv84a F6).
        let span = self.files[origin.file.0 as usize].span(start, start + len);
        if let Some(d) = self.syms_here().ambiguous_use(&word, span) {
            self.report_moved(vec![d]);
            return Some(Reported::issued());
        }
        let ty = self.syms_here().named_type(&word)?;
        let at = self.word_origin(origin, start, start + len);
        let cols: Vec<&str> = columns.iter().map(|c| c.text).collect();
        let remedy = format!(
            "name a record whose fields are the columns: table {name}: R ({})",
            cols.join(", ")
        );
        let decl = format!("table {name}");
        self.wrong_sort(at, (&word, &ty), ("a record", &decl), remedy)
    }

    /// `origin`'s file, spanning `start..end`.
    pub(super) fn word_origin(&self, origin: Origin, start: usize, end: usize) -> Origin {
        Origin {
            span: Span {
                start: start as u32,
                end: end as u32,
            },
            ..origin
        }
    }

    /// D-TYPE-MISMATCH at `at`, the written type `text` of a `decl` (`table
    /// foes`, `pool ps`) that must be a `wanted` (`a record`, `an actor
    /// kind`), resolved as `ty`: `expected a record in table foes, found
    /// u8 (u8)`. None where `ty` says nothing the message can name (a
    /// member of a module ldh-std does not embed), which stays the gap.
    #[inline(never)]
    pub(super) fn wrong_sort(
        &mut self,
        at: Origin,
        (text, ty): (&str, &Ty),
        (wanted, decl): (&str, &str),
        remedy: String,
    ) -> Option<Reported> {
        let got = match ty {
            Ty::Record(n) => format!("the record {n}"),
            Ty::Enum(n) => format!("the enum {n}"),
            Ty::Union(n) => format!("the union {n}"),
            Ty::Kind(n) => format!("the kind {n}"),
            Ty::Protocol(n) => format!("the protocol {n}"),
            Ty::Unknown if self.syms_here().def(text) == Some(Def::Scene) => {
                format!("the scene {text}")
            }
            Ty::Unknown => return None,
            t => t.to_string(),
        };
        let message = format!("expected {wanted} in {decl}, found {got} ({text})");
        let d = Diagnostic::new(Code::TypeMismatch, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        self.report_moved(vec![d]);
        Some(Reported::issued())
    }
}
