//! L-MAGIC-NUMBER (08 ▸ Lint catalog; the strongly typed principle): a
//! number written three times or more in one file's code, spelled the same
//! way each time, wants a name. At its first site.
//!
//! Reach: the numeric literals the author wrote in the bodies of actors,
//! scenes and callables (scripts, handlers and their guards), by the typed
//! AST's literals whose origin is the literal itself; a top-level
//! constant's use, which the typed AST folds to its value, and a folded
//! operation are not literals there. Not counted: 0 and 1, which are
//! identities rather than quantities; a declaration's literals (a `let`'s
//! initializer names its number, and defaults, table rows and maps are
//! data); and a test's, whose expected values repeat by nature.
//!
//! The remedy's name is `NAME`: what the number means is the author's to
//! say. Its type is the literal's at the first site.

use std::collections::BTreeMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Expr, ExprKind, Printer};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

/// How many sites make a number magic.
const TIMES: usize = 3;

#[derive(Default)]
struct Literals<'a> {
    found: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Literals<'a> {
    fn expr(&mut self, e: &'a Expr) {
        if matches!(e.kind, ExprKind::Const(_)) {
            self.found.push(e);
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut lits = Literals::default();
    for u in walk::units(cx) {
        if u.owner != Owner::Test {
            walk::unit(&u, &mut lits);
        }
    }
    // By file, then by spelling, each site in source order.
    let mut by: BTreeMap<(u32, &str), Vec<&Expr>> = BTreeMap::new();
    for e in lits.found {
        if !cx.own(e.origin) || e.origin.sugar.is_some() {
            continue;
        }
        let text = cx.text(e.origin).trim();
        if !text.starts_with(|c: char| c.is_ascii_digit()) || matches!(text, "0" | "1") {
            continue;
        }
        by.entry((e.origin.file.0, text)).or_default().push(e);
    }
    let printer = Printer::new(cx.typed);
    let mut out = Vec::new();
    for ((_, text), mut sites) in by {
        if sites.len() < TIMES {
            continue;
        }
        sites.sort_by_key(|e| e.origin.span.start);
        let first = sites[0];
        let mut lines: Vec<u32> = sites.iter().map(|e| cx.line(e.origin)).collect();
        lines.dedup();
        let lines: Vec<String> = lines.iter().map(|l| format!(":{l}")).collect();
        let name = cx.parse(first.origin).file_name();
        let file = name.rsplit('/').next().unwrap_or(name);
        let count = sites.len().to_string();
        let ty = printer.ty(&first.ty);
        out.push(cx.diag(
            Code::MagicNumber,
            first.origin,
            &[
                ("literal", text),
                ("count", &count),
                ("file", file),
                ("sites", &lines.join(", ")),
                ("name", "NAME"),
                ("ty", &ty),
            ],
        ));
    }
    out
}
