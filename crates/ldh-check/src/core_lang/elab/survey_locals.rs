//! A read-only hook for `scripts/strict_types_survey.py` (rulings ▸
//! Eighty-first round 2): each literal-only local the elaborator types,
//! with its initializer's own type, the type it settled on, and what
//! moved it. Off unless [`literal_locals`] runs, so `check` pays one
//! thread-local read per body.

use std::cell::RefCell;
use std::collections::HashMap;

use ldh_syntax::Parse;
use ldh_tables::Scalar;

use super::super::resolve::Slot;
use super::Elab;
use super::if_expr::default_scalar;
use super::infer_locals::{Decl, Writes};

/// One literal-only local, as the elaborator typed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiteralLocal {
    /// The name of the file its initializer is in, as parsed (a std
    /// module's when the elaborator reaches one), and the initializer's
    /// text.
    pub file_name: String,
    pub text: String,
    /// The file and byte span of its initializer.
    pub file: u32,
    pub start: u32,
    pub end: u32,
    /// Its initializer's own type: the smallest holding its literals.
    pub init: Option<Scalar>,
    /// Its literals' own type, the later literal writes' included.
    pub own: Option<Scalar>,
    /// The type it was given.
    pub ty: Option<Scalar>,
    /// It has literal writes, steps (`k = k + 1`), or typed writes
    /// (a typed value, or `&k` to an `inout` parameter).
    pub literal_writes: bool,
    pub steps: bool,
    pub typed_writes: bool,
}

/// The rows so far by (file, start, end), while the hook is on.
type Rows = HashMap<(u32, u32, u32), LiteralLocal>;

thread_local! {
    static ROWS: RefCell<Option<Rows>> = const { RefCell::new(None) };
}

/// `files` checked, and every literal-only local the elaborator typed on
/// the way, once each, in source order.
pub fn literal_locals(files: &[Parse]) -> (crate::Checked<'_>, Vec<LiteralLocal>) {
    ROWS.with(|r| *r.borrow_mut() = Some(HashMap::new()));
    let checked = crate::check(files);
    let rows = ROWS.with(|r| r.borrow_mut().take()).unwrap_or_default();
    let mut rows: Vec<_> = rows.into_values().collect();
    rows.sort_by_key(|r| (r.file, r.start, r.end));
    (checked, rows)
}

impl<'a> Elab<'a, '_> {
    /// Records the body's literal-only locals when the hook is on. A body
    /// elaborated more than once (quietly, then loud) keeps its last.
    #[inline(never)]
    pub(super) fn survey_literal_locals(
        &mut self,
        decls: &[Decl<'_, 'a>],
        writes: &HashMap<Slot, Writes<'_, 'a>>,
    ) {
        if !ROWS.with(|r| r.borrow().is_some()) {
            return;
        }
        for d in decls {
            let init = {
                let lits = self.literals_of(d.init);
                default_scalar(&lits)
            };
            let lit = &self.frame.literal;
            let w = writes.get(&d.slot);
            let o = d.init.origin;
            let parse = self.files.get(o.file.0 as usize);
            let text = parse
                .and_then(|p| p.source().get(o.span.start as usize..o.span.end as usize))
                .unwrap_or_default()
                .to_owned();
            let row = LiteralLocal {
                file_name: parse.map(|p| p.file_name().to_owned()).unwrap_or_default(),
                text,
                file: o.file.0,
                start: o.span.start,
                end: o.span.end,
                init,
                own: lit.own.get(&d.slot).copied(),
                ty: lit.types.get(&d.slot).copied(),
                literal_writes: w.is_some_and(|w| !w.literals.is_empty()),
                steps: w.is_some_and(|w| !w.steps.is_empty()),
                typed_writes: w.is_some_and(|w| w.typed),
            };
            ROWS.with(|r| {
                if let Some(rows) = r.borrow_mut().as_mut() {
                    rows.insert((row.file, row.start, row.end), row);
                }
            });
        }
    }
}
