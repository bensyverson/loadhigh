//! D-VAR-NOT-STARTED (question 558 (b), rulings ▸ Eighty-ninth round 2):
//! every top-level `var` starts at power-on in declaration order, file by
//! file in the program's order (04 ▸ Power-on), so a `var`'s start that
//! reads a `var` declared at or after it reads a value that does not exist
//! yet. Its start is its initializer outside a stored template's holes,
//! the defaults it reaches, and the bodies of the `fn`s either calls
//! (start_reach.rs); with no initializer, its type's defaults. Once per
//! `var` and `var` read, at the first place, the read labeled when it is
//! not in the initializer itself.
//!
//! A top-level `let` reading a `var` at all is D-LET-NOT-CONSTANT's, and a
//! `let` read is a constant, so neither is judged here. A proc's call is
//! D-PROC-IN-EXPRESSION's at the `var`, so its body is not followed.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::Defaults;
use crate::start_walk::{Body, Reach};
use crate::symbols::Def;
use crate::tile_handles::label;

/// A `var` a start reads early: its name, the range in the start's `var`
/// through which it is reached, and, when the read is not in the
/// initializer itself, its file, range and body.
type Early<'a> = (
    &'a str,
    (usize, usize),
    Option<(usize, (usize, usize), Body<'a>)>,
);

/// The diagnostics of every top-level `var`'s start in `program`.
pub(crate) fn check<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    reach: &Reach<'_, 'a>,
) -> Vec<Diagnostic> {
    // Where each `var` is declared, the first of a name (a second is
    // D-DECLARED-TWICE).
    let mut declared: HashMap<&str, (usize, usize)> = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            if let Some(name) = item.binding().and_then(|b| b.name()) {
                declared
                    .entry(name.text)
                    .or_insert((file, name.token.start));
            }
        }
    }
    if declared.is_empty() {
        return Vec::new();
    }
    let read_at = |file: usize, node: Node<'a>| -> Option<(&'a str, (usize, usize))> {
        if node.kind() != NodeKind::NameRef
            || program.resolutions.get(&NodeKey::of(file, node))
                != Some(&Resolution::Item(Def::Var))
        {
            return None;
        }
        let read = node.text().trim();
        declared.get(read).map(|at| (read, *at))
    };
    let summaries = reach.summaries(|_, file, node| read_at(file, node));
    // Each summary's reads by where the `var` read is declared, the last
    // first, so a start takes only those declared at or after it.
    let by_decl: Vec<Vec<usize>> = summaries
        .iter()
        .map(|s| {
            let mut order: Vec<usize> = (0..s.len()).collect();
            order.sort_by_key(|&k| std::cmp::Reverse(s[k].key.1));
            order
        })
        .collect();
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            let Some(name) = item.binding().and_then(|b| b.name()) else {
                continue;
            };
            let var = name.text;
            let here = (file, name.token.start);
            let has_init = item.binding().and_then(|b| b.init()).is_some();
            // Each `var` read early, at its first place.
            let mut early: Vec<Early<'a>> = Vec::new();
            let mut seen: HashSet<&str> = HashSet::new();
            for root in reach.roots(file, &item) {
                if let Some(node) = root.node
                    && let Some((read, at)) = read_at(file, node)
                    && at >= here
                    && seen.insert(read)
                {
                    early.push((read, root.root, None));
                }
                for &b in &root.reached {
                    let s = &summaries[b];
                    let mut found: Vec<usize> = by_decl[b]
                        .iter()
                        .copied()
                        .take_while(|&k| s[k].key.1 >= here)
                        .collect();
                    found.sort_unstable();
                    for k in found {
                        let f = &s[k];
                        if seen.insert(f.key.0) {
                            early.push((
                                f.key.0,
                                root.root,
                                Some((f.file, f.node.range(), f.body)),
                            ));
                        }
                    }
                }
            }
            for (read, root, inner) in early {
                let reader = if has_init {
                    format!("the initializer of var {var}")
                } else {
                    format!("the start of var {var}")
                };
                let span = parse.span(root.0, root.1);
                let args = [("reader", reader.as_str()), ("read", read), ("var", var)];
                let d = if read == var {
                    Diagnostic::from_catalog_also(Code::VarNotStarted, span, &args).map(|d| {
                        d.with_remedy(format!("start {var} at a constant and set it in a script"))
                    })
                } else {
                    Diagnostic::from_catalog(Code::VarNotStarted, span, &args)
                }
                .expect("08's template for D-VAR-NOT-STARTED");
                let d = match inner {
                    Some((f, (s, e), body)) => {
                        let who = match body {
                            Body::Default(i) => defaults.list[i].describe(),
                            Body::Fn(name) => format!("fn {name}"),
                        };
                        d.with_label(program.files[f].span(s, e), format!("{who} reads {read}"))
                    }
                    None => d,
                };
                out.push(d.with_item(label(&item, root.0)));
            }
        }
    }
    out
}
