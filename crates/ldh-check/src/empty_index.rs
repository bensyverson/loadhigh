//! D-INDEX-OF-EMPTY (review rv161 F3; question 786 (a)): a typed index
//! counts the values below its collection's length (03 ▸ Arrays, Tables),
//! so the index of a table with no rows, a pool of capacity 0 or a
//! top-level array of length 0 has no value, and neither has an empty
//! table's `Row` (review rv169 F2; question 856 (a)); each is refused
//! wherever its type is written, through the arrays, rings and optionals
//! around it.
//! The declarations' post-pass gives it (decl_checks.rs), as it gives
//! D-TYPE-TOO-BIG over the same written types.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, Node, TypeRef};

use crate::symbols::{Def, Symbols};
use crate::ty::Ty;

/// Every written type in `item` that is, under arrays, rings and
/// optionals, the index of an empty collection or the row of an empty
/// table, into `out`.
pub(crate) fn written(
    syms: &Symbols<'_>,
    parse: &Parse,
    item: &Item<'_>,
    out: &mut Vec<Diagnostic>,
) {
    let mut stack = vec![Node::new(item.syntax(), item.source_text())];
    while let Some(node) = stack.pop() {
        let Some(t) = TypeRef::cast(node) else {
            stack.extend(node.children());
            continue;
        };
        let Ok(ty) = syms.resolve_type(t) else {
            continue;
        };
        let (name, word) = match base(&ty) {
            Ty::Index(name, _) => (name, "Index"),
            // A table's row names are its index's twin (question 856 (a)).
            Ty::Row(name, _) => (name, "Row"),
            _ => continue,
        };
        let Some((owner, what)) = empty(syms, name) else {
            continue;
        };
        let (start, end) = node.range();
        let d = Diagnostic::from_catalog(
            Code::IndexOfEmpty,
            parse.span(start, end),
            &[
                ("ty", &format!("{name}.{word}")),
                ("owner", &owner),
                ("what", what),
            ],
        );
        out.push(d.expect("08's template for D-INDEX-OF-EMPTY"));
    }
}

/// `ty` under its arrays, rings and optionals.
fn base(mut ty: &Ty) -> &Ty {
    loop {
        match ty {
            Ty::Array(t, _) | Ty::Ring(t, _) | Ty::Optional(t) => ty = t,
            t => return t,
        }
    }
}

/// The collection `name` names, as a diagnostic names it, and what it
/// counts, when it surely holds none: a table's rows, a pool's slots or a
/// top-level array's elements. None where it holds some, or its length is
/// not known here.
fn empty(syms: &Symbols<'_>, name: &str) -> Option<(String, &'static str)> {
    let (n, owner, what) = match syms.def(name) {
        Some(Def::Table) => (syms.tables.get(name)?.rows?, "table", "rows"),
        Some(Def::Pool) => (syms.pools.get(name)?.capacity?, "pool", "slots"),
        def => match syms.global(name)? {
            Ty::Array(_, Some(n)) => {
                let word = if def == Some(Def::Const) {
                    "let"
                } else {
                    "var"
                };
                (*n, word, "elements")
            }
            _ => return None,
        },
    };
    (n == 0).then(|| (format!("{owner} {name}"), what))
}
